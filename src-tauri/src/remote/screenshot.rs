use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use uuid::Uuid;

use crate::adb::runner::classify_device_state_error;
use crate::adb::{validate_serial, AdbError, AdbRunner};

use super::RemoteError;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
pub const MAX_PNG_BYTES: u64 = 32 * 1024 * 1024; // 32 MiB
const MAX_STDERR_BYTES: u64 = 1024 * 1024; // 1 MiB
const SCREENSHOT_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotResult {
    pub saved_path: String,
    pub width_px: u32,
    pub height_px: u32,
}

/// Validates the 8-byte PNG signature and extracts `(width_px, height_px)` from the IHDR chunk.
pub fn parse_png_dimensions(bytes: &[u8]) -> Result<(u32, u32), RemoteError> {
    if bytes.len() < 24 {
        return Err(RemoteError::InvalidImage(
            "Screenshot output is too short to be a valid PNG image.".to_string(),
        ));
    }
    if &bytes[..8] != PNG_SIGNATURE {
        return Err(RemoteError::InvalidImage(
            "Screenshot output does not contain a valid PNG signature.".to_string(),
        ));
    }
    let ihdr_len = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if ihdr_len != 13 || &bytes[12..16] != b"IHDR" {
        return Err(RemoteError::InvalidImage(
            "PNG image is missing a valid IHDR header chunk.".to_string(),
        ));
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width == 0 || height == 0 {
        return Err(RemoteError::InvalidImage(
            "PNG header reports invalid zero dimensions.".to_string(),
        ));
    }
    Ok((width, height))
}

/// Generates a deterministic screenshot filename (`tv-studio-YYYYMMDD-HHMMSS.png`).
pub fn screenshot_filename(now: DateTime<Utc>) -> String {
    format!("tv-studio-{}.png", now.format("%Y%m%d-%H%M%S"))
}

fn unique_screenshot_path(save_dir: &Path, now: DateTime<Utc>) -> PathBuf {
    let base = screenshot_filename(now);
    let candidate = save_dir.join(&base);
    if !candidate.exists() {
        return candidate;
    }
    let stem = base.trim_end_matches(".png");
    for idx in 1u32..=999 {
        let numbered = save_dir.join(format!("{stem}-{idx}.png"));
        if !numbered.exists() {
            return numbered;
        }
    }
    save_dir.join(format!("{stem}-{}.png", Uuid::new_v4()))
}

fn write_atomic_bytes(dest: &Path, bytes: &[u8]) -> Result<(), RemoteError> {
    let parent = dest
        .parent()
        .ok_or_else(|| RemoteError::Storage("Invalid screenshot destination path.".into()))?;
    fs::create_dir_all(parent).map_err(|e| {
        RemoteError::Storage(format!(
            "Failed to create screenshot directory {}: {e}",
            parent.display()
        ))
    })?;

    let tmp_path = parent.join(format!(".tv-studio-shot-{}.tmp", Uuid::new_v4()));
    let write_res = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp_path, dest)?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(RemoteError::Storage(format!(
            "Failed to write {}: {err}",
            dest.display()
        )));
    }

    Ok(())
}

/// Captures a PNG screenshot directly from the TV using `adb -s <serial> exec-out screencap -p`,
/// validates its PNG header, and saves it atomically inside `save_dir`.
pub async fn take_screenshot(
    runner: &AdbRunner,
    serial: &str,
    save_dir: &Path,
) -> Result<ScreenshotResult, RemoteError> {
    let clean_serial = validate_serial(serial)?;
    let args = ["-s", clean_serial.as_str(), "exec-out", "screencap", "-p"];

    let mut cmd = Command::new(&runner.binary().path);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|e| {
        AdbError::Io(format!(
            "Unable to spawn `{}`: {e}",
            runner.binary().path.display()
        ))
    })?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let read_and_wait = async {
        let stdout_fut = async move {
            let mut buf = Vec::new();
            if let Some(pipe) = stdout_pipe.take() {
                pipe.take(MAX_PNG_BYTES + 1).read_to_end(&mut buf).await?;
            }
            if buf.len() as u64 > MAX_PNG_BYTES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Screenshot PNG exceeded the 32 MiB safety limit.",
                ));
            }
            Ok::<Vec<u8>, std::io::Error>(buf)
        };
        let stderr_fut = async move {
            let mut buf = Vec::new();
            if let Some(pipe) = stderr_pipe.take() {
                pipe.take(MAX_STDERR_BYTES + 1)
                    .read_to_end(&mut buf)
                    .await?;
            }
            if buf.len() as u64 > MAX_STDERR_BYTES {
                buf.truncate(MAX_STDERR_BYTES as usize);
            }
            Ok::<Vec<u8>, std::io::Error>(buf)
        };

        let (stdout_res, stderr_res, status_res) =
            tokio::join!(stdout_fut, stderr_fut, child.wait());
        Ok::<(Vec<u8>, Vec<u8>, i32), std::io::Error>((
            stdout_res?,
            stderr_res?,
            status_res?.code().unwrap_or(-1),
        ))
    };

    let (stdout_bytes, stderr_bytes, exit_code) =
        match tokio::time::timeout(SCREENSHOT_TIMEOUT, read_and_wait).await {
            Ok(Ok(res)) => res,
            Ok(Err(e)) => return Err(AdbError::Io(e.to_string()).into()),
            Err(_) => {
                return Err(AdbError::Timeout {
                    command: format!("-s {clean_serial} exec-out screencap -p"),
                    timeout_ms: SCREENSHOT_TIMEOUT.as_millis() as u64,
                }
                .into());
            }
        };

    if exit_code != 0 {
        let stderr_str = String::from_utf8_lossy(&stderr_bytes).into_owned();
        if let Some(mapped) = classify_device_state_error(&stderr_str, "") {
            return Err(mapped.into());
        }
        return Err(AdbError::CommandFailed {
            command: format!("-s {clean_serial} exec-out screencap -p"),
            exit_code: Some(exit_code),
            stdout: String::new(),
            stderr: stderr_str,
        }
        .into());
    }

    let (width_px, height_px) = parse_png_dimensions(&stdout_bytes)?;
    let dest = unique_screenshot_path(save_dir, Utc::now());
    write_atomic_bytes(&dest, &stdout_bytes)?;

    Ok(ScreenshotResult {
        saved_path: dest.to_string_lossy().into_owned(),
        width_px,
        height_px,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn minimal_png_header(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(24);
        bytes.extend_from_slice(PNG_SIGNATURE);
        bytes.extend_from_slice(&13u32.to_be_bytes()); // IHDR length
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes
    }

    #[test]
    fn parses_valid_png_ihdr_dimensions() {
        let bytes = minimal_png_header(1920, 1080);
        assert_eq!(parse_png_dimensions(&bytes).unwrap(), (1920, 1080));

        let uhd = minimal_png_header(3840, 2160);
        assert_eq!(parse_png_dimensions(&uhd).unwrap(), (3840, 2160));
    }

    #[test]
    fn rejects_invalid_png_headers() {
        assert!(parse_png_dimensions(&[]).is_err());
        assert!(parse_png_dimensions(b"not a png at all 1234567890").is_err());

        let mut bad_chunk = minimal_png_header(1280, 720);
        bad_chunk[12..16].copy_from_slice(b"IDAT");
        assert!(parse_png_dimensions(&bad_chunk).is_err());

        let zero_dim = minimal_png_header(0, 720);
        assert!(parse_png_dimensions(&zero_dim).is_err());
    }

    #[test]
    fn formats_screenshot_filename_deterministically() {
        let dt = Utc.with_ymd_and_hms(2026, 12, 20, 7, 45, 9).unwrap();
        assert_eq!(screenshot_filename(dt), "tv-studio-20261220-074509.png");
    }

    #[test]
    fn writes_bytes_atomically_and_handles_collisions() {
        let dir = std::env::temp_dir().join(format!("tv_studio_shot_test_{}", Uuid::new_v4()));
        let dt = Utc.with_ymd_and_hms(2026, 12, 20, 8, 0, 0).unwrap();
        let data = minimal_png_header(1280, 720);

        let first = unique_screenshot_path(&dir, dt);
        write_atomic_bytes(&first, &data).unwrap();
        assert_eq!(fs::read(&first).unwrap(), data);

        let second = unique_screenshot_path(&dir, dt);
        assert_ne!(first, second);
        assert!(second
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with("-1.png"));

        let _ = fs::remove_dir_all(&dir);
    }
}
