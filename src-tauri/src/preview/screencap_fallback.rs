use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::watch;

use crate::adb::runner::classify_device_state_error;
use crate::adb::{validate_serial, AdbRunner};

use super::session::{PreviewFrameCallback, PreviewStateCallback};
use super::{
    pack_binary_frame, PreviewError, PreviewFrameFormat, PreviewStateEvent, PreviewStateKind,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
pub const DEFAULT_FALLBACK_FPS: u32 = 2;
pub const MIN_FALLBACK_FPS: u32 = 1;
pub const MAX_FALLBACK_FPS: u32 = 5;

const SCREENCAP_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_CONSECUTIVE_ERRORS: u32 = 5;
const DRM_CONSECUTIVE_THRESHOLD: u32 = 3;
const MAX_SCREENCAP_BYTES: u64 = 32 * 1024 * 1024;
const MAX_STDERR_BYTES: u64 = 1024 * 1024;

/// Clamps the fallback polling FPS into a Wi-Fi-friendly `1..=5` FPS range.
pub fn clamp_fallback_fps(requested: Option<u32>) -> u32 {
    requested
        .unwrap_or(DEFAULT_FALLBACK_FPS)
        .clamp(MIN_FALLBACK_FPS, MAX_FALLBACK_FPS)
}

/// Validates the PNG signature and extracts `(width, height)` from the leading IHDR chunk.
pub fn parse_png_dimensions(bytes: &[u8]) -> Result<(u32, u32), PreviewError> {
    if bytes.len() < 24 {
        return Err(PreviewError::ScreencapFailed(format!(
            "PNG frame too short ({} bytes).",
            bytes.len()
        )));
    }
    if bytes[0..8] != PNG_SIGNATURE {
        return Err(PreviewError::ScreencapFailed(
            "Invalid PNG signature in screencap output.".to_string(),
        ));
    }

    let ihdr_len = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let chunk_type = &bytes[12..16];
    if ihdr_len != 13 || chunk_type != b"IHDR" {
        return Err(PreviewError::ScreencapFailed(
            "Missing or malformed PNG IHDR chunk in screencap output.".to_string(),
        ));
    }

    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width == 0 || height == 0 {
        return Err(PreviewError::ScreencapFailed(format!(
            "Invalid PNG dimensions in screencap output: {width}x{height}"
        )));
    }

    Ok((width, height))
}

/// Heuristic detector for DRM/FLAG_SECURE black screens returned by `screencap -p`.
/// Emits advisory state transitions while allowing frames to keep flowing so the UI
/// recovers automatically when the user leaves DRM-protected content.
#[derive(Debug, Default)]
pub struct DrmHeuristic {
    frame_count: u64,
    last_byte_len: Option<usize>,
    consecutive_suspicious: u32,
    currently_blocked: bool,
}

impl DrmHeuristic {
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates one frame and returns:
    /// - `Some(true)` when transitioning into `DrmBlocked`
    /// - `Some(false)` when clearing back out of `DrmBlocked`
    /// - `None` when state did not change
    pub fn observe(&mut self, byte_len: usize, width: u32, height: u32) -> Option<bool> {
        self.frame_count += 1;
        let raw_pixels = (width as u64).saturating_mul(height as u64);
        if raw_pixels == 0 {
            return None;
        }

        // Unusually tiny for resolution (< 0.15% of raw pixel count).
        let is_tiny = (byte_len as u64).saturating_mul(10_000) < raw_pixels.saturating_mul(15);

        // Identical small size after frame 3 (< 1% of raw pixel count).
        let is_identical_small = self.frame_count > DRM_CONSECUTIVE_THRESHOLD as u64
            && self.last_byte_len == Some(byte_len)
            && (byte_len as u64).saturating_mul(100) < raw_pixels;

        self.last_byte_len = Some(byte_len);

        if is_tiny || is_identical_small {
            self.consecutive_suspicious = self.consecutive_suspicious.saturating_add(1);
            if !self.currently_blocked && self.consecutive_suspicious >= DRM_CONSECUTIVE_THRESHOLD {
                self.currently_blocked = true;
                return Some(true);
            }
            return None;
        }

        self.consecutive_suspicious = 0;
        if self.currently_blocked {
            self.currently_blocked = false;
            return Some(false);
        }
        None
    }

    pub fn is_blocked(&self) -> bool {
        self.currently_blocked
    }
}

/// Runs `adb -s <serial> exec-out screencap -p` and returns raw binary PNG bytes
/// (avoiding lossy UTF-8 conversion).
pub async fn capture_screencap_png(
    runner: &AdbRunner,
    serial: &str,
    timeout: Duration,
) -> Result<Vec<u8>, PreviewError> {
    let clean_serial = validate_serial(serial)?;
    let mut cmd = Command::new(&runner.binary().path);
    cmd.args(["-s", &clean_serial, "exec-out", "screencap", "-p"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| PreviewError::Io(format!("Unable to spawn adb screencap: {e}")))?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let read_fut = async {
        let out_task = async move {
            let mut buf = Vec::new();
            if let Some(pipe) = stdout_pipe.take() {
                let mut limited = pipe.take(MAX_SCREENCAP_BYTES + 1);
                limited.read_to_end(&mut buf).await?;
            }
            Ok::<Vec<u8>, std::io::Error>(buf)
        };
        let err_task = async move {
            let mut buf = Vec::new();
            if let Some(pipe) = stderr_pipe.take() {
                let mut limited = pipe.take(MAX_STDERR_BYTES);
                limited.read_to_end(&mut buf).await?;
            }
            Ok::<Vec<u8>, std::io::Error>(buf)
        };

        let (out_res, err_res, status_res) = tokio::join!(out_task, err_task, child.wait());
        Ok::<(Vec<u8>, Vec<u8>, std::process::ExitStatus), std::io::Error>((
            out_res?,
            err_res?,
            status_res?,
        ))
    };

    let (stdout_bytes, stderr_bytes, status) = match tokio::time::timeout(timeout, read_fut).await {
        Ok(Ok(res)) => res,
        Ok(Err(err)) => return Err(PreviewError::Io(err.to_string())),
        Err(_) => {
            return Err(PreviewError::ScreencapFailed(format!(
                "screencap timed out after {}ms",
                timeout.as_millis()
            )));
        }
    };

    if !status.success() {
        let stderr_str = String::from_utf8_lossy(&stderr_bytes);
        let stdout_str = String::from_utf8_lossy(&stdout_bytes);
        if let Some(mapped) = classify_device_state_error(&stderr_str, &stdout_str) {
            return Err(PreviewError::Adb(mapped));
        }
        return Err(PreviewError::ScreencapFailed(format!(
            "screencap exited with {:?}: {}",
            status.code(),
            stderr_str.trim()
        )));
    }

    if (stdout_bytes.len() as u64) > MAX_SCREENCAP_BYTES {
        return Err(PreviewError::ScreencapFailed(
            "screencap output exceeded the 32 MiB safety limit.".to_string(),
        ));
    }

    // Validate PNG header before returning bytes.
    let _ = parse_png_dimensions(&stdout_bytes)?;
    Ok(stdout_bytes)
}

/// Adaptive `adb exec-out screencap -p` polling loop for live preview fallback.
pub async fn run_screencap_fallback(
    runner: AdbRunner,
    serial: String,
    session_id: String,
    requested_fps: Option<u32>,
    mut cancel_rx: watch::Receiver<bool>,
    on_state: PreviewStateCallback,
    on_frame: PreviewFrameCallback,
) {
    let target_fps = clamp_fallback_fps(requested_fps);
    let target_interval = Duration::from_secs_f64(1.0 / target_fps as f64);

    let mut sequence: u64 = 0;
    let mut consecutive_errors: u32 = 0;
    let mut drm = DrmHeuristic::new();
    let mut fps_window_start = Instant::now();
    let mut fps_frame_count: u32 = 0;
    let exit_state: (PreviewStateKind, Option<String>);

    loop {
        if *cancel_rx.borrow() {
            exit_state = (PreviewStateKind::Stopped, Some("Preview stopped.".into()));
            break;
        }

        let cycle_start = Instant::now();
        let capture_res = tokio::select! {
            res = capture_screencap_png(&runner, &serial, SCREENCAP_TIMEOUT) => res,
            _ = cancel_rx.changed() => {
                exit_state = (PreviewStateKind::Stopped, Some("Preview stopped.".into()));
                break;
            }
        };

        match capture_res {
            Ok(png_bytes) => {
                consecutive_errors = 0;
                let (width, height) = match parse_png_dimensions(&png_bytes) {
                    Ok(dims) => dims,
                    Err(err) => {
                        consecutive_errors += 1;
                        if consecutive_errors >= MAX_CONSECUTIVE_ERRORS {
                            exit_state = (PreviewStateKind::Error, Some(err.to_string()));
                            break;
                        }
                        continue;
                    }
                };

                if let Some(blocked) = drm.observe(png_bytes.len(), width, height) {
                    if blocked {
                        on_state(PreviewStateEvent {
                            session_id: session_id.clone(),
                            state: PreviewStateKind::DrmBlocked,
                            fps: None,
                            message: Some(
                                "Screen appears black or DRM-protected (FLAG_SECURE). Frames will resume automatically when leaving protected content."
                                    .to_string(),
                            ),
                        });
                    } else {
                        on_state(PreviewStateEvent {
                            session_id: session_id.clone(),
                            state: PreviewStateKind::Fallback,
                            fps: None,
                            message: Some("Preview content recovered.".to_string()),
                        });
                    }
                }

                match pack_binary_frame(
                    PreviewFrameFormat::Png,
                    width,
                    height,
                    sequence,
                    true,
                    &png_bytes,
                ) {
                    Ok(frame_bytes) => on_frame(frame_bytes),
                    Err(err) => {
                        exit_state = (PreviewStateKind::Error, Some(err.to_string()));
                        break;
                    }
                }
                sequence += 1;
                fps_frame_count += 1;

                let window_elapsed = fps_window_start.elapsed();
                if window_elapsed >= Duration::from_secs(2) && !drm.is_blocked() {
                    let fps = fps_frame_count as f32 / window_elapsed.as_secs_f32();
                    on_state(PreviewStateEvent {
                        session_id: session_id.clone(),
                        state: PreviewStateKind::Fallback,
                        fps: Some((fps * 10.0).round() / 10.0),
                        message: None,
                    });
                    fps_window_start = Instant::now();
                    fps_frame_count = 0;
                }
            }
            Err(err) => {
                consecutive_errors += 1;
                if consecutive_errors >= MAX_CONSECUTIVE_ERRORS {
                    exit_state = (
                        PreviewStateKind::Error,
                        Some(format!(
                            "Screencap fallback stopped after {consecutive_errors} errors: {err}"
                        )),
                    );
                    break;
                }
            }
        }

        let elapsed = cycle_start.elapsed();
        let sleep_dur = if consecutive_errors > 0 {
            Duration::from_millis(400)
        } else {
            target_interval.saturating_sub(elapsed)
        };

        if !sleep_dur.is_zero() {
            tokio::select! {
                _ = tokio::time::sleep(sleep_dur) => {}
                _ = cancel_rx.changed() => {
                    exit_state = (PreviewStateKind::Stopped, Some("Preview stopped.".into()));
                    break;
                }
            }
        }
    }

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

    fn synthetic_png_header(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(32);
        bytes.extend_from_slice(&PNG_SIGNATURE);
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        bytes
    }

    #[test]
    fn clamps_fallback_fps_to_wifi_safe_range() {
        assert_eq!(clamp_fallback_fps(None), DEFAULT_FALLBACK_FPS);
        assert_eq!(clamp_fallback_fps(Some(0)), MIN_FALLBACK_FPS);
        assert_eq!(clamp_fallback_fps(Some(3)), 3);
        assert_eq!(clamp_fallback_fps(Some(30)), MAX_FALLBACK_FPS);
    }

    #[test]
    fn parses_valid_png_ihdr_dimensions() {
        let png = synthetic_png_header(1920, 1080);
        assert_eq!(parse_png_dimensions(&png).unwrap(), (1920, 1080));
    }

    #[test]
    fn rejects_invalid_png_headers() {
        assert!(parse_png_dimensions(&[0u8; 10]).is_err());

        let mut bad_sig = synthetic_png_header(1280, 720);
        bad_sig[0] = 0x00;
        assert!(parse_png_dimensions(&bad_sig).is_err());

        let mut bad_chunk = synthetic_png_header(1280, 720);
        bad_chunk[12..16].copy_from_slice(b"IDAT");
        assert!(parse_png_dimensions(&bad_chunk).is_err());

        let zero_dim = synthetic_png_header(0, 720);
        assert!(parse_png_dimensions(&zero_dim).is_err());
    }

    #[test]
    fn drm_heuristic_detects_tiny_frames_and_recovers() {
        let mut drm = DrmHeuristic::new();
        // 1920x1080 = 2,073,600 pixels -> 0.15% threshold is ~3,110 bytes
        assert_eq!(drm.observe(1_500, 1920, 1080), None);
        assert_eq!(drm.observe(1_500, 1920, 1080), None);
        assert_eq!(drm.observe(1_500, 1920, 1080), Some(true));
        assert!(drm.is_blocked());
        // Already blocked -> no duplicate transition
        assert_eq!(drm.observe(1_200, 1920, 1080), None);
        // Normal frame clears automatically
        assert_eq!(drm.observe(250_000, 1920, 1080), Some(false));
        assert!(!drm.is_blocked());
    }

    #[test]
    fn drm_heuristic_detects_identical_small_frames_after_frame_3() {
        let mut drm = DrmHeuristic::new();
        // 10,000 bytes is ~0.48% of 1920x1080 (not < 0.15%, but < 1% and identical)
        assert_eq!(drm.observe(10_000, 1920, 1080), None); // frame 1
        assert_eq!(drm.observe(10_000, 1920, 1080), None); // frame 2
        assert_eq!(drm.observe(10_000, 1920, 1080), None); // frame 3
        assert_eq!(drm.observe(10_000, 1920, 1080), None); // frame 4 -> count 1
        assert_eq!(drm.observe(10_000, 1920, 1080), None); // frame 5 -> count 2
        assert_eq!(drm.observe(10_000, 1920, 1080), Some(true)); // frame 6 -> count 3 -> blocked
    }

    #[test]
    fn drm_heuristic_ignores_static_normal_frames() {
        let mut drm = DrmHeuristic::new();
        for _ in 0..10 {
            assert_eq!(drm.observe(400_000, 1920, 1080), None);
        }
        assert!(!drm.is_blocked());
    }
}
