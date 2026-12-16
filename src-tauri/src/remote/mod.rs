pub mod input;
pub mod keys;
pub mod screenshot;

use thiserror::Error;

use crate::adb::AdbError;

pub use input::{
    clamp_swipe_duration, escape_android_input_text, send_key_event, send_swipe, send_tap,
    send_text_input, validate_coord, DEFAULT_SWIPE_DURATION_MS, MAX_COORD, MAX_INPUT_TEXT_LEN,
    MAX_SWIPE_DURATION_MS, MIN_SWIPE_DURATION_MS,
};
pub use keys::{resolve_key_code, KeyCodeInput};
pub use screenshot::{
    parse_png_dimensions, screenshot_filename, take_screenshot, ScreenshotResult, PNG_SIGNATURE,
};

#[derive(Debug, Clone, Error)]
pub enum RemoteError {
    #[error(transparent)]
    Adb(#[from] AdbError),

    #[error("{0}")]
    InvalidInput(String),

    #[error("{0}")]
    InvalidImage(String),

    #[error("Failed to save screenshot: {0}")]
    Storage(String),
}

impl RemoteError {
    /// Returns the exact `SCREAMING_SNAKE_CASE` error code defined in `docs/IPC_CONTRACT.md`.
    pub fn error_code_str(&self) -> &'static str {
        match self {
            RemoteError::Adb(err) => err.error_code_str(),
            RemoteError::InvalidInput(_) => "INVALID_INPUT",
            RemoteError::InvalidImage(_) => "ADB_COMMAND_FAILED",
            RemoteError::Storage(_) => "STORAGE_ERROR",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            RemoteError::Adb(err) => err.is_recoverable(),
            RemoteError::InvalidInput(_)
            | RemoteError::InvalidImage(_)
            | RemoteError::Storage(_) => true,
        }
    }
}
