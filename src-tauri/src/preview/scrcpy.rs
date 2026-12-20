use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::sync::watch;
use uuid::Uuid;

use crate::adb::{validate_serial, AdbRunner};

use super::session::{PreviewFrameCallback, PreviewStateCallback};
use super::{
    pack_binary_frame, PreviewError, PreviewFrameFormat, PreviewStateEvent, PreviewStateKind,
    StartPreviewRequest,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Must match the pinned scrcpy release version in `scripts/fetch-sidecars.mjs`.
pub const SCRCPY_SERVER_VERSION: &str = "5.1";
pub const SCRCPY_ENV_VAR: &str = "TVSTUDIO_SCRCPY_SERVER";
pub const REMOTE_SCRCPY_JAR_PATH: &str = "/data/local/tmp/tvstudio-scrcpy-server.jar";

pub const SCRCPY_CODEC_H264: u32 = 0x6832_3634; // ASCII "h264"
pub const SCRCPY_PACKET_FLAG_CONFIG: u64 = 1u64 << 62;
pub const SCRCPY_PACKET_FLAG_KEY_FRAME: u64 = 1u64 << 61;
pub const SCRCPY_PACKET_PTS_MASK: u64 = SCRCPY_PACKET_FLAG_KEY_FRAME - 1;

pub const DEFAULT_MAX_SIZE: u32 = 1280;
pub const DEFAULT_MAX_FPS: u32 = 30;
pub const DEFAULT_BIT_RATE: u32 = 4_000_000;

const MIN_MAX_SIZE: u32 = 240;
const MAX_MAX_SIZE: u32 = 3840;
const MIN_MAX_FPS: u32 = 1;
const MAX_MAX_FPS: u32 = 60;
const MIN_BIT_RATE: u32 = 250_000;
const MAX_BIT_RATE: u32 = 20_000_000;

const MAX_PACKET_SIZE_BYTES: usize = 8 * 1024 * 1024;
const PUSH_TIMEOUT: Duration = Duration::from_secs(15);
const FORWARD_TIMEOUT: Duration = Duration::from_secs(8);
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(5);
const STARTUP_CONNECT_TIMEOUT: Duration = Duration::from_secs(7);
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrcpyVideoHeader {
    pub device_name: String,
    pub codec_id: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrcpyFrameHeader {
    pub pts_us: u64,
    pub is_config: bool,
    pub is_key_frame: bool,
    pub packet_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrcpyStreamConfig {
    pub max_size: u32,
    pub max_fps: u32,
    pub bit_rate: u32,
    pub scid: String,
}

impl ScrcpyStreamConfig {
    pub fn from_request(request: &StartPreviewRequest) -> Self {
        let max_size = request
            .max_size
            .unwrap_or(DEFAULT_MAX_SIZE)
            .clamp(MIN_MAX_SIZE, MAX_MAX_SIZE);
        let max_fps = request
            .max_fps
            .unwrap_or(DEFAULT_MAX_FPS)
            .clamp(MIN_MAX_FPS, MAX_MAX_FPS);
        let bit_rate = request
            .bit_rate
            .unwrap_or(DEFAULT_BIT_RATE)
            .clamp(MIN_BIT_RATE, MAX_BIT_RATE);
        Self {
            max_size,
            max_fps,
            bit_rate,
            scid: generate_scid(),
        }
    }
}

/// Generates a random 31-bit lowercase hex `scid` string (8 hex chars, MSB always 0 as required by scrcpy).
pub fn generate_scid() -> String {
    let raw = Uuid::new_v4().as_u128() as u32;
    let masked = raw & 0x7FFF_FFFF;
    format!("{masked:08x}")
}

/// Builds discrete `adb shell` argument tokens to launch `com.genymobile.scrcpy.Server`.
/// Never invokes a local shell; uses `env CLASSPATH=...` and strictly bounded numeric/hex values.
pub fn build_scrcpy_args(version: &str, config: &ScrcpyStreamConfig) -> Vec<String> {
    vec![
        "env".to_string(),
        format!("CLASSPATH={REMOTE_SCRCPY_JAR_PATH}"),
        "app_process".to_string(),
        "/".to_string(),
        "com.genymobile.scrcpy.Server".to_string(),
        version.to_string(),
        format!("scid={}", config.scid),
        "log_level=info".to_string(),
        "tunnel_forward=true".to_string(),
        "audio=false".to_string(),
        "control=false".to_string(),
        "video_codec=h264".to_string(),
        format!("max_size={}", config.max_size),
        format!("max_fps={}", config.max_fps),
        format!("video_bit_rate={}", config.bit_rate),
        "send_device_meta=true".to_string(),
        "send_frame_meta=true".to_string(),
        "send_dummy_byte=true".to_string(),
        "send_stream_meta=true".to_string(),
    ]
}

/// scrcpy 5.1 Streamer.writeSessionMeta emits a 12-byte record before the
/// first config packet and again when the encoder restarts. It has no payload.
fn session_size(header: &[u8; 12]) -> Result<Option<(u32, u32)>, PreviewError> {
    if header[0] & 0x80 == 0 {
        return Ok(None);
    }
    let width = u32::from_be_bytes(header[4..8].try_into().unwrap());
    let height = u32::from_be_bytes(header[8..12].try_into().unwrap());
    if width == 0 || height == 0 || width > 16384 || height > 16384 {
        return Err(PreviewError::Protocol(format!(
            "Invalid scrcpy dimensions: {width}x{height}"
        )));
    }
    Ok(Some((width, height)))
}

/// After the dummy byte, read device name (64), codec (4), and initial session (12).
pub fn parse_scrcpy_video_header(bytes: &[u8]) -> Result<ScrcpyVideoHeader, PreviewError> {
    if bytes.len() < 80 {
        return Err(PreviewError::Protocol(format!(
            "scrcpy video header truncated: expected 80 bytes, got {}",
            bytes.len()
        )));
    }

    let name_raw = &bytes[0..64];
    let name_end = name_raw
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(name_raw.len());
    let device_name = String::from_utf8_lossy(&name_raw[..name_end])
        .trim()
        .to_string();

    let codec_id = u32::from_be_bytes([bytes[64], bytes[65], bytes[66], bytes[67]]);
    if codec_id != SCRCPY_CODEC_H264 {
        return Err(PreviewError::Protocol(format!(
            "Unsupported scrcpy video codec id: 0x{codec_id:08x} (expected h264 / 0x{SCRCPY_CODEC_H264:08x})"
        )));
    }
    let (width, height) = session_size(bytes[68..80].try_into().unwrap())?
        .ok_or_else(|| PreviewError::Protocol("Missing initial scrcpy session metadata".into()))?;

    Ok(ScrcpyVideoHeader {
        device_name,
        codec_id,
        width,
        height,
    })
}

/// Parses a 12-byte scrcpy frame header (8-byte PTS/flags + 4-byte big-endian payload size).
pub fn parse_scrcpy_frame_header(bytes: &[u8]) -> Result<ScrcpyFrameHeader, PreviewError> {
    if bytes.len() < 12 {
        return Err(PreviewError::Protocol(format!(
            "scrcpy frame header truncated: expected 12 bytes, got {}",
            bytes.len()
        )));
    }

    let pts_and_flags = u64::from_be_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]);
    let packet_size = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);

    if packet_size == 0 || (packet_size as usize) > MAX_PACKET_SIZE_BYTES {
        return Err(PreviewError::Protocol(format!(
            "Invalid scrcpy frame packet size: {packet_size} bytes"
        )));
    }

    Ok(ScrcpyFrameHeader {
        pts_us: pts_and_flags & SCRCPY_PACKET_PTS_MASK,
        is_config: (pts_and_flags & SCRCPY_PACKET_FLAG_CONFIG) != 0,
        is_key_frame: (pts_and_flags & SCRCPY_PACKET_FLAG_KEY_FRAME) != 0,
        packet_size,
    })
}

/// Scans an H.264 Annex-B byte stream for an IDR slice NAL unit (type 5).
pub fn contains_h264_idr(data: &[u8]) -> bool {
    let mut i = 0usize;
    let len = data.len();

    while i + 3 < len {
        if data[i] == 0 && data[i + 1] == 0 {
            let nal_offset = if data[i + 2] == 1 {
                Some(i + 3)
            } else if i + 4 < len && data[i + 2] == 0 && data[i + 3] == 1 {
                Some(i + 4)
            } else {
                None
            };

            if let Some(pos) = nal_offset {
                if pos < len {
                    let nal_type = data[pos] & 0x1F;
                    if nal_type == 5 {
                        return true;
                    }
                    i = pos + 1;
                    continue;
                }
            }
        }
        i += 1;
    }

    false
}

/// Parses the assigned local TCP port printed by `adb forward tcp:0 localabstract:...`.
pub fn parse_adb_forward_port(stdout: &str) -> Result<u16, PreviewError> {
    let trimmed = stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .ok_or_else(|| {
            PreviewError::ScrcpyFailed(
                "adb forward did not return an assigned local port.".to_string(),
            )
        })?;

    let port = trimmed.parse::<u16>().map_err(|_| {
        PreviewError::ScrcpyFailed(format!(
            "Could not parse assigned port from adb forward output: '{trimmed}'"
        ))
    })?;

    if port == 0 {
        return Err(PreviewError::ScrcpyFailed(
            "adb forward returned invalid port 0.".to_string(),
        ));
    }

    Ok(port)
}

/// Locates `scrcpy-server.jar` via env var, bundled resource directory, executable dir, or dev paths.
pub fn locate_scrcpy_server(resource_dir: Option<&Path>) -> Result<PathBuf, PreviewError> {
    if let Ok(env_val) = std::env::var(SCRCPY_ENV_VAR) {
        let trimmed = env_val.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if path.is_file() {
                return Ok(path);
            }
            return Err(PreviewError::ServerNotFound(format!(
                "{SCRCPY_ENV_VAR} points to missing file '{}'",
                path.display()
            )));
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = resource_dir {
        candidates.push(dir.join("resources").join("scrcpy-server.jar"));
        candidates.push(dir.join("scrcpy-server.jar"));
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join("resources").join("scrcpy-server.jar"));
            candidates.push(exe_dir.join("scrcpy-server.jar"));
        }
    }

    #[cfg(debug_assertions)]
    {
        candidates.push(PathBuf::from("src-tauri/resources/scrcpy-server.jar"));
        candidates.push(PathBuf::from("resources/scrcpy-server.jar"));
    }

    for candidate in candidates {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    Err(PreviewError::ServerNotFound(
        "scrcpy-server.jar is not bundled yet. Run `node scripts/fetch-sidecars.mjs` or set TVSTUDIO_SCRCPY_SERVER."
            .to_string(),
    ))
}

struct ScrcpyCleanupGuard {
    runner: AdbRunner,
    serial: String,
    local_port: Option<u16>,
    jar_pushed: bool,
    child: Option<Child>,
    cleaned: bool,
}

impl ScrcpyCleanupGuard {
    fn new(runner: AdbRunner, serial: String) -> Self {
        Self {
            runner,
            serial,
            local_port: None,
            jar_pushed: false,
            child: None,
            cleaned: false,
        }
    }

    async fn cleanup(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;

        if let Some(mut child) = self.child.take() {
            let _ = child.start_kill();
            let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
        }

        if let Some(port) = self.local_port.take() {
            let spec = format!("tcp:{port}");
            let _ = self
                .runner
                .run_for_serial(
                    &self.serial,
                    &["forward", "--remove", &spec],
                    CLEANUP_TIMEOUT,
                )
                .await;
        }

        if self.jar_pushed {
            self.jar_pushed = false;
            let _ = self
                .runner
                .shell_allow_nonzero(
                    &self.serial,
                    &["rm", "-f", REMOTE_SCRCPY_JAR_PATH],
                    CLEANUP_TIMEOUT,
                )
                .await;
        }
    }
}

impl Drop for ScrcpyCleanupGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.start_kill();
        }
    }
}

pub struct PreparedScrcpySession {
    stream: TcpStream,
    header: ScrcpyVideoHeader,
    guard: ScrcpyCleanupGuard,
}

impl PreparedScrcpySession {
    pub fn header(&self) -> &ScrcpyVideoHeader {
        &self.header
    }

    pub async fn cleanup(&mut self) {
        self.guard.cleanup().await;
    }
}

/// Pushes `scrcpy-server.jar`, sets up `adb forward`, starts `app_process`, connects,
/// and reads the initial dummy byte + 80-byte video header.
/// On any failure, cleans up all remote/local resources before returning the error.
pub async fn prepare_scrcpy_session(
    runner: &AdbRunner,
    resource_dir: Option<&Path>,
    serial: &str,
    request: &StartPreviewRequest,
    cancel_rx: &mut watch::Receiver<bool>,
) -> Result<PreparedScrcpySession, PreviewError> {
    let clean_serial = validate_serial(serial)?;
    let jar_path = locate_scrcpy_server(resource_dir)?;
    let jar_path_str = jar_path.to_string_lossy().into_owned();
    let config = ScrcpyStreamConfig::from_request(request);

    let mut guard = ScrcpyCleanupGuard::new(runner.clone(), clean_serial.clone());

    // 1. Push scrcpy-server.jar to /data/local/tmp/tvstudio-scrcpy-server.jar
    if let Err(err) = runner
        .run_for_serial(
            &clean_serial,
            &["push", &jar_path_str, REMOTE_SCRCPY_JAR_PATH],
            PUSH_TIMEOUT,
        )
        .await
    {
        guard.cleanup().await;
        return Err(PreviewError::Adb(err));
    }
    guard.jar_pushed = true;

    if *cancel_rx.borrow() {
        guard.cleanup().await;
        return Err(PreviewError::ScrcpyFailed("Preview cancelled.".to_string()));
    }

    // 2. Forward an ephemeral local TCP port to localabstract:scrcpy_<scid>
    let remote_abstract = format!("localabstract:scrcpy_{}", config.scid);
    let forward_out = match runner
        .run_for_serial(
            &clean_serial,
            &["forward", "tcp:0", &remote_abstract],
            FORWARD_TIMEOUT,
        )
        .await
    {
        Ok(out) => out,
        Err(err) => {
            guard.cleanup().await;
            return Err(PreviewError::Adb(err));
        }
    };
    let local_port = match parse_adb_forward_port(&forward_out.stdout) {
        Ok(port) => port,
        Err(err) => {
            guard.cleanup().await;
            return Err(err);
        }
    };
    guard.local_port = Some(local_port);

    // 3. Launch scrcpy-server via discrete adb shell args
    let server_args = build_scrcpy_args(SCRCPY_SERVER_VERSION, &config);
    let mut cmd = Command::new(&runner.binary().path);
    cmd.arg("-s")
        .arg(&clean_serial)
        .arg("shell")
        .args(&server_args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) => {
            guard.cleanup().await;
            return Err(PreviewError::ScrcpyFailed(format!(
                "Failed to spawn scrcpy adb shell process: {err}"
            )));
        }
    };
    guard.child = Some(child);

    // 4. Connect to forwarded port and wait for the dummy byte
    let addr = format!("127.0.0.1:{local_port}");
    let deadline = Instant::now() + STARTUP_CONNECT_TIMEOUT;
    let mut connected_stream: Option<TcpStream> = None;

    while Instant::now() < deadline {
        if *cancel_rx.borrow() {
            guard.cleanup().await;
            return Err(PreviewError::ScrcpyFailed("Preview cancelled.".to_string()));
        }

        // Check whether server process exited early.
        if let Some(child) = guard.child.as_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                let stderr = read_child_stderr(child).await;
                guard.cleanup().await;
                let detail = if stderr.is_empty() {
                    format!("exit status {status}")
                } else {
                    format!("exit status {status}: {stderr}")
                };
                return Err(PreviewError::ScrcpyFailed(format!(
                    "scrcpy-server exited before streaming ({detail})"
                )));
            }
        }

        if let Ok(Ok(mut stream)) =
            tokio::time::timeout(Duration::from_millis(600), TcpStream::connect(&addr)).await
        {
            let _ = stream.set_nodelay(true);
            let mut dummy = [0u8; 1];
            match tokio::time::timeout(Duration::from_millis(1000), stream.read_exact(&mut dummy))
                .await
            {
                Ok(Ok(_)) => {
                    connected_stream = Some(stream);
                    break;
                }
                Ok(Err(_)) | Err(_) => {
                    // Server abstract socket isn't accepting yet; retry until deadline.
                }
            }
        }

        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(150)) => {}
            _ = cancel_rx.changed() => {
                if *cancel_rx.borrow() {
                    guard.cleanup().await;
                    return Err(PreviewError::ScrcpyFailed("Preview cancelled.".to_string()));
                }
            }
        }
    }

    let mut stream = match connected_stream {
        Some(s) => s,
        None => {
            guard.cleanup().await;
            return Err(PreviewError::ScrcpyFailed(
                "Timed out waiting for scrcpy-server video stream handshake.".to_string(),
            ));
        }
    };

    // 5. Read the scrcpy 5.1 stream header and initial session metadata
    let mut header_buf = [0u8; 80];
    match tokio::time::timeout(HEADER_READ_TIMEOUT, stream.read_exact(&mut header_buf)).await {
        Ok(Ok(_)) => {}
        Ok(Err(err)) => {
            guard.cleanup().await;
            return Err(PreviewError::Protocol(format!(
                "Failed to read scrcpy video header: {err}"
            )));
        }
        Err(_) => {
            guard.cleanup().await;
            return Err(PreviewError::ScrcpyFailed(
                "Timed out reading scrcpy video metadata header.".to_string(),
            ));
        }
    }

    let header = match parse_scrcpy_video_header(&header_buf) {
        Ok(h) => h,
        Err(err) => {
            guard.cleanup().await;
            return Err(err);
        }
    };

    Ok(PreparedScrcpySession {
        stream,
        header,
        guard,
    })
}

async fn read_child_stderr(child: &mut Child) -> String {
    let Some(mut stderr) = child.stderr.take() else {
        return String::new();
    };
    let mut buf = Vec::new();
    let _ = tokio::time::timeout(Duration::from_millis(400), stderr.read_to_end(&mut buf)).await;
    String::from_utf8_lossy(&buf).trim().to_string()
}

/// Streams H.264 NAL packets from a prepared scrcpy session until cancelled or disconnected.
/// Always cleans up the adb forward rule, remote jar, and server process on exit.
pub async fn run_scrcpy_stream(
    mut prepared: PreparedScrcpySession,
    session_id: String,
    mut cancel_rx: watch::Receiver<bool>,
    on_state: PreviewStateCallback,
    on_frame: PreviewFrameCallback,
) {
    let mut width = prepared.header.width;
    let mut height = prepared.header.height;
    let device_name = prepared.header.device_name.clone();

    on_state(PreviewStateEvent {
        session_id: session_id.clone(),
        state: PreviewStateKind::Streaming,
        fps: None,
        message: if device_name.is_empty() {
            Some(format!("scrcpy H.264 stream connected ({width}x{height})"))
        } else {
            Some(format!(
                "scrcpy H.264 stream connected: {device_name} ({width}x{height})"
            ))
        },
    });

    let mut sequence: u64 = 0;
    let mut fps_window_start = Instant::now();
    let mut fps_frame_count: u32 = 0;
    let mut frame_hdr_buf = [0u8; 12];
    let mut payload_buf: Vec<u8> = Vec::with_capacity(64 * 1024);
    let exit_state: (PreviewStateKind, Option<String>);

    loop {
        if *cancel_rx.borrow() {
            exit_state = (PreviewStateKind::Stopped, Some("Preview stopped.".into()));
            break;
        }

        let read_hdr_res = tokio::select! {
            res = prepared.stream.read_exact(&mut frame_hdr_buf) => res,
            _ = cancel_rx.changed() => {
                exit_state = (PreviewStateKind::Stopped, Some("Preview stopped.".into()));
                break;
            }
        };

        if let Err(err) = read_hdr_res {
            exit_state = (
                PreviewStateKind::Error,
                Some(format!("scrcpy video stream closed: {err}")),
            );
            break;
        }

        match session_size(&frame_hdr_buf) {
            Ok(Some(size)) => {
                (width, height) = size;
                continue;
            }
            Ok(None) => {}
            Err(err) => {
                exit_state = (PreviewStateKind::Error, Some(err.to_string()));
                break;
            }
        }
        let frame_hdr = match parse_scrcpy_frame_header(&frame_hdr_buf) {
            Ok(h) => h,
            Err(err) => {
                exit_state = (PreviewStateKind::Error, Some(err.to_string()));
                break;
            }
        };

        let pkt_len = frame_hdr.packet_size as usize;
        if pkt_len > MAX_PACKET_SIZE_BYTES {
            exit_state = (
                PreviewStateKind::Error,
                Some(format!(
                    "scrcpy video packet exceeded {MAX_PACKET_SIZE_BYTES} bytes."
                )),
            );
            break;
        }
        payload_buf.resize(pkt_len, 0);
        let read_payload_res = tokio::select! {
            res = prepared.stream.read_exact(&mut payload_buf[..pkt_len]) => res,
            _ = cancel_rx.changed() => {
                exit_state = (PreviewStateKind::Stopped, Some("Preview stopped.".into()));
                break;
            }
        };

        if let Err(err) = read_payload_res {
            exit_state = (
                PreviewStateKind::Error,
                Some(format!("scrcpy video payload read failed: {err}")),
            );
            break;
        }

        let is_keyframe = !frame_hdr.is_config
            && (frame_hdr.is_key_frame || contains_h264_idr(&payload_buf[..pkt_len]));

        match pack_binary_frame(
            PreviewFrameFormat::H264,
            width,
            height,
            sequence,
            is_keyframe,
            &payload_buf[..pkt_len],
        ) {
            Ok(frame_bytes) => on_frame(frame_bytes),
            Err(err) => {
                exit_state = (PreviewStateKind::Error, Some(err.to_string()));
                break;
            }
        }
        sequence += 1;

        if !frame_hdr.is_config {
            fps_frame_count += 1;
            let elapsed = fps_window_start.elapsed();
            if elapsed >= Duration::from_secs(1) {
                let fps = fps_frame_count as f32 / elapsed.as_secs_f32();
                on_state(PreviewStateEvent {
                    session_id: session_id.clone(),
                    state: PreviewStateKind::Streaming,
                    fps: Some((fps * 10.0).round() / 10.0),
                    message: None,
                });
                fps_window_start = Instant::now();
                fps_frame_count = 0;
            }
        }
    }

    prepared.cleanup().await;

    let (kind, message) = exit_state;
    on_state(PreviewStateEvent {
        session_id,
        state: kind,
        fps: None,
        message,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_31bit_hex_scid() {
        let scid = generate_scid();
        assert_eq!(scid.len(), 8);
        assert!(scid
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        let value = u32::from_str_radix(&scid, 16).unwrap();
        assert_eq!(value & 0x8000_0000, 0);
    }

    #[test]
    fn builds_discrete_scrcpy_args_with_expected_flags() {
        let cfg = ScrcpyStreamConfig {
            max_size: 1280,
            max_fps: 30,
            bit_rate: 4_000_000,
            scid: "1a2b3c4d".into(),
        };
        let args = build_scrcpy_args(SCRCPY_SERVER_VERSION, &cfg);
        assert_eq!(args[0], "env");
        assert_eq!(args[1], format!("CLASSPATH={REMOTE_SCRCPY_JAR_PATH}"));
        assert_eq!(args[2], "app_process");
        assert_eq!(args[3], "/");
        assert_eq!(args[4], "com.genymobile.scrcpy.Server");
        assert_eq!(args[5], "5.1");
        assert!(args.contains(&"scid=1a2b3c4d".to_string()));
        assert!(args.contains(&"tunnel_forward=true".to_string()));
        assert!(args.contains(&"audio=false".to_string()));
        assert!(args.contains(&"control=false".to_string()));
        assert!(args.contains(&"video_codec=h264".to_string()));
        assert!(args.contains(&"max_size=1280".to_string()));
        assert!(args.contains(&"max_fps=30".to_string()));
        assert!(args.contains(&"video_bit_rate=4000000".to_string()));
    }

    #[test]
    fn clamps_stream_config_bounds() {
        let req = StartPreviewRequest {
            serial: None,
            mode: None,
            max_size: Some(10),
            max_fps: Some(240),
            bit_rate: Some(100),
        };
        let cfg = ScrcpyStreamConfig::from_request(&req);
        assert_eq!(cfg.max_size, MIN_MAX_SIZE);
        assert_eq!(cfg.max_fps, MAX_MAX_FPS);
        assert_eq!(cfg.bit_rate, MIN_BIT_RATE);
    }

    #[test]
    fn parses_valid_scrcpy_video_header() {
        let mut buf = [0u8; 80];
        let name = b"Chromecast HD";
        buf[..name.len()].copy_from_slice(name);
        buf[64..68].copy_from_slice(&SCRCPY_CODEC_H264.to_be_bytes());
        buf[68] = 0x80;
        buf[72..76].copy_from_slice(&1280u32.to_be_bytes());
        buf[76..80].copy_from_slice(&720u32.to_be_bytes());

        let parsed = parse_scrcpy_video_header(&buf).unwrap();
        assert_eq!(parsed.device_name, "Chromecast HD");
        assert_eq!(parsed.codec_id, SCRCPY_CODEC_H264);
        assert_eq!(parsed.width, 1280);
        assert_eq!(parsed.height, 720);
    }

    #[test]
    fn rejects_invalid_scrcpy_video_header() {
        assert!(parse_scrcpy_video_header(&[0u8; 10]).is_err());

        let mut bad_codec = [0u8; 80];
        bad_codec[64..68].copy_from_slice(b"hevc");
        bad_codec[68] = 0x80;
        bad_codec[72..76].copy_from_slice(&1280u32.to_be_bytes());
        bad_codec[76..80].copy_from_slice(&720u32.to_be_bytes());
        assert!(parse_scrcpy_video_header(&bad_codec).is_err());

        let mut zero_dim = [0u8; 80];
        zero_dim[64..68].copy_from_slice(&SCRCPY_CODEC_H264.to_be_bytes());
        zero_dim[68] = 0x80;
        assert!(parse_scrcpy_video_header(&zero_dim).is_err());
    }

    #[test]
    fn distinguishes_resize_records_from_h264_packets() {
        let resize = [0x80, 0, 0, 1, 0, 0, 5, 0, 0, 0, 2, 208];
        assert_eq!(session_size(&resize).unwrap(), Some((1280, 720)));
        for flags in [0, 0x40, 0x20] {
            let mut packet = [0; 12];
            packet[0] = flags;
            assert_eq!(session_size(&packet).unwrap(), None);
        }
    }

    #[test]
    fn parses_scrcpy_frame_header_flags_and_pts() {
        let mut hdr = [0u8; 12];
        let pts: u64 = 123_456;
        let pts_flags = (1u64 << 61) | pts;
        hdr[0..8].copy_from_slice(&pts_flags.to_be_bytes());
        hdr[8..12].copy_from_slice(&4096u32.to_be_bytes());

        let parsed = parse_scrcpy_frame_header(&hdr).unwrap();
        assert_eq!(parsed.pts_us, pts);
        assert!(!parsed.is_config);
        assert!(parsed.is_key_frame);
        assert_eq!(parsed.packet_size, 4096);

        let cfg_flags = 1u64 << 62;
        hdr[0..8].copy_from_slice(&cfg_flags.to_be_bytes());
        hdr[8..12].copy_from_slice(&32u32.to_be_bytes());
        let parsed_cfg = parse_scrcpy_frame_header(&hdr).unwrap();
        assert!(parsed_cfg.is_config);
        assert!(!parsed_cfg.is_key_frame);
        assert_eq!(parsed_cfg.pts_us, 0);
        assert_eq!(parsed_cfg.packet_size, 32);
    }

    #[test]
    fn rejects_invalid_scrcpy_frame_header() {
        assert!(parse_scrcpy_frame_header(&[0u8; 8]).is_err());

        let mut zero_size = [0u8; 12];
        zero_size[8..12].copy_from_slice(&0u32.to_be_bytes());
        assert!(parse_scrcpy_frame_header(&zero_size).is_err());

        let mut huge_size = [0u8; 12];
        huge_size[8..12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(parse_scrcpy_frame_header(&huge_size).is_err());
    }

    #[test]
    fn detects_h264_idr_nal_units() {
        // 4-byte start code + SPS (type 7) + 3-byte start code + IDR (type 5)
        let with_idr = [
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1F, 0x00, 0x00, 0x01, 0x65, 0x88,
        ];
        assert!(contains_h264_idr(&with_idr));

        // 3-byte start code + IDR directly
        let short_idr = [0x00, 0x00, 0x01, 0x25, 0xAA];
        assert!(contains_h264_idr(&short_idr));

        // Non-IDR P-slice (type 1) and SPS (type 7) only
        let non_idr = [
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x00, 0x01, 0x41, 0x9A,
        ];
        assert!(!contains_h264_idr(&non_idr));

        assert!(!contains_h264_idr(&[]));
        assert!(!contains_h264_idr(&[0x00, 0x00, 0x01]));
    }

    #[test]
    fn parses_adb_forward_assigned_port() {
        assert_eq!(parse_adb_forward_port("54321\n").unwrap(), 54321);
        assert_eq!(parse_adb_forward_port("\n  49152 \r\n").unwrap(), 49152);
        assert!(parse_adb_forward_port("").is_err());
        assert!(parse_adb_forward_port("0\n").is_err());
        assert!(parse_adb_forward_port("error: device offline").is_err());
    }
}
