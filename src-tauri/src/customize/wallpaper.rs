use std::fs;
use std::path::Path;
use std::time::Duration;

use image::imageops::FilterType;
use image::{ImageFormat, ImageReader, Limits};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adb::{validate_serial, AdbRunner};

use super::CustomizeError;

const MAX_IMAGE_BYTES: u64 = 25 * 1024 * 1024; // 25 MiB
const MAX_SOURCE_DIMENSION: u32 = 16_384;
const MAX_DECODE_ALLOC_BYTES: u64 = 128 * 1024 * 1024; // 128 MiB bomb guard
const DEFAULT_WIDTH: u32 = 1920;
const DEFAULT_HEIGHT: u32 = 1080;
const MIN_TARGET_DIM: u32 = 640;
const MAX_TARGET_DIM: u32 = 3840;

const REMOTE_WALLPAPER_DIR: &str = "/sdcard/Pictures/TVStudio";
const REMOTE_WALLPAPER_PATH: &str = "/sdcard/Pictures/TVStudio/wallpaper.jpg";
const PUSH_TIMEOUT: Duration = Duration::from_secs(20);
const SHELL_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperMode {
    Wallpaper,
    Screensaver,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyWallpaperResult {
    pub applied: bool,
    pub remote_path: String,
    pub width_px: u32,
    pub height_px: u32,
    pub message: String,
}

/// Clamps requested wallpaper output dimensions safely into `640..=3840`.
pub fn clamp_target_dimensions(width: Option<u32>, height: Option<u32>) -> (u32, u32) {
    let w = width
        .unwrap_or(DEFAULT_WIDTH)
        .clamp(MIN_TARGET_DIM, MAX_TARGET_DIM);
    let h = height
        .unwrap_or(DEFAULT_HEIGHT)
        .clamp(MIN_TARGET_DIM, MAX_TARGET_DIM);
    (w, h)
}

/// Validates a local image file path (regular non-symlink file, allowed extension, size limit).
pub fn validate_local_image_path(path: &Path) -> Result<(), CustomizeError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err(CustomizeError::InvalidInput(
            "Select a .png, .jpg, .jpeg, or .webp image file.".to_string(),
        ));
    }

    let meta = fs::symlink_metadata(path).map_err(|err| {
        CustomizeError::InvalidInput(format!(
            "Image file '{}' is not accessible: {err}",
            path.display()
        ))
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(CustomizeError::InvalidInput(
            "Image path must be a regular file (symlinks are not allowed).".to_string(),
        ));
    }
    if meta.len() == 0 {
        return Err(CustomizeError::InvalidInput(
            "Selected image file is empty.".to_string(),
        ));
    }
    if meta.len() > MAX_IMAGE_BYTES {
        return Err(CustomizeError::InvalidInput(
            "Selected image exceeds the 25 MiB limit.".to_string(),
        ));
    }
    Ok(())
}

/// Validates, decodes (with decompression-bomb limits), center-crops/resizes to target TV resolution,
/// pushes to `/sdcard/Pictures/TVStudio/wallpaper.jpg`, and refreshes MediaStore.
pub async fn set_screensaver_or_wallpaper(
    runner: &AdbRunner,
    serial: &str,
    image_path: &Path,
    mode: WallpaperMode,
    target_width: Option<u32>,
    target_height: Option<u32>,
) -> Result<ApplyWallpaperResult, CustomizeError> {
    let clean_serial = validate_serial(serial)?;
    validate_local_image_path(image_path)?;
    let (out_w, out_h) = clamp_target_dimensions(target_width, target_height);

    let src_path = image_path.to_path_buf();
    let temp_output = std::env::temp_dir().join(format!("tvstudio-wp-{}.jpg", Uuid::new_v4()));
    let temp_output_clone = temp_output.clone();

    // Perform CPU-bound decode + Lanczos3 crop/resize off the async runtime thread.
    let encode_res = tokio::task::spawn_blocking(move || -> Result<(), CustomizeError> {
        let mut reader = ImageReader::open(&src_path)
            .map_err(|e| CustomizeError::Image(format!("Failed to open image: {e}")))?
            .with_guessed_format()
            .map_err(|e| CustomizeError::Image(format!("Failed to detect image format: {e}")))?;

        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_SOURCE_DIMENSION);
        limits.max_image_height = Some(MAX_SOURCE_DIMENSION);
        limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
        reader.limits(limits);

        let img = reader
            .decode()
            .map_err(|e| CustomizeError::Image(format!("Failed to decode image: {e}")))?;

        let resized = img.resize_to_fill(out_w, out_h, FilterType::CatmullRom);
        let rgb = resized.to_rgb8();

        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut out_file = opts.open(&temp_output_clone).map_err(|e| {
            CustomizeError::Storage(format!("Failed to create temporary wallpaper file: {e}"))
        })?;
        image::DynamicImage::ImageRgb8(rgb)
            .write_to(&mut out_file, ImageFormat::Jpeg)
            .map_err(|e| CustomizeError::Image(format!("Failed to encode JPEG wallpaper: {e}")))?;
        out_file.sync_all().map_err(|e| {
            CustomizeError::Storage(format!("Failed to flush temporary wallpaper file: {e}"))
        })?;
        Ok(())
    })
    .await
    .map_err(|e| CustomizeError::Image(format!("Image worker failed: {e}")))?;

    if let Err(err) = encode_res {
        let _ = fs::remove_file(&temp_output);
        return Err(err);
    }

    let push_flow = async {
        runner
            .shell(
                &clean_serial,
                &["mkdir", "-p", REMOTE_WALLPAPER_DIR],
                SHELL_TIMEOUT,
            )
            .await?;

        let temp_str = temp_output.to_string_lossy().into_owned();
        runner
            .run_for_serial(
                &clean_serial,
                &["push", &temp_str, REMOTE_WALLPAPER_PATH],
                PUSH_TIMEOUT,
            )
            .await?;

        let file_uri = format!("file://{REMOTE_WALLPAPER_PATH}");
        let _ = runner
            .shell_allow_nonzero(
                &clean_serial,
                &[
                    "am",
                    "broadcast",
                    "-a",
                    "android.intent.action.MEDIA_SCANNER_SCAN_FILE",
                    "-d",
                    &file_uri,
                ],
                SHELL_TIMEOUT,
            )
            .await;

        Ok::<(), CustomizeError>(())
    }
    .await;

    // Always clean up local temp file regardless of push outcome.
    let _ = fs::remove_file(&temp_output);
    push_flow?;

    let message = match mode {
        WallpaperMode::Wallpaper => format!(
            "Saved {out_w}x{out_h} wallpaper to {REMOTE_WALLPAPER_PATH}. Google TV Home does not apply custom wallpaper directly. Select the file in Projectivy Launcher, FLauncher, or your launcher settings."
        ),
        WallpaperMode::Screensaver => format!(
            "Saved {out_w}x{out_h} image to {REMOTE_WALLPAPER_PATH} for your screensaver. Point Aerial Views, Projectivy, or Google Photos Ambient Mode to the TVStudio folder."
        ),
    };

    Ok(ApplyWallpaperResult {
        applied: true,
        remote_path: REMOTE_WALLPAPER_PATH.to_string(),
        width_px: out_w,
        height_px: out_h,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_target_dimensions_safely() {
        assert_eq!(clamp_target_dimensions(None, None), (1920, 1080));
        assert_eq!(clamp_target_dimensions(Some(100), Some(100)), (640, 640));
        assert_eq!(
            clamp_target_dimensions(Some(9999), Some(9999)),
            (3840, 3840)
        );
    }

    #[test]
    fn rejects_invalid_image_extensions_and_missing_files() {
        assert!(validate_local_image_path(Path::new("/nonexistent/file.txt")).is_err());
        assert!(validate_local_image_path(Path::new("/nonexistent/file.svg")).is_err());
        assert!(validate_local_image_path(Path::new("/nonexistent/file.png")).is_err());
    }
}
