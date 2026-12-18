pub mod deeplink;
pub mod diagnostics;
pub mod launcher;
pub mod wallpaper;

use thiserror::Error;

use crate::adb::AdbError;

pub use deeplink::{launch_deep_link, LaunchDeepLinkResult};
pub use diagnostics::{export_diagnostic_report, ExportDiagnosticResult};
pub use launcher::{
    list_launchers, restore_default_launcher, set_default_launcher, LauncherApp,
    RestoreLauncherResult, SetLauncherResult,
};
pub use wallpaper::{set_screensaver_or_wallpaper, ApplyWallpaperResult, WallpaperMode};

#[derive(Debug, Clone, Error)]
pub enum CustomizeError {
    #[error(transparent)]
    Adb(#[from] AdbError),

    #[error("{0}")]
    InvalidInput(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Image processing error: {0}")]
    Image(String),

    #[error("{0}")]
    CommandFailed(String),
}

impl CustomizeError {
    /// Returns the exact `SCREAMING_SNAKE_CASE` error code defined in `docs/IPC_CONTRACT.md`.
    pub fn error_code_str(&self) -> &'static str {
        match self {
            CustomizeError::Adb(err) => err.error_code_str(),
            CustomizeError::InvalidInput(_) | CustomizeError::Image(_) => "INVALID_INPUT",
            CustomizeError::Storage(_) => "STORAGE_ERROR",
            CustomizeError::CommandFailed(_) => "ADB_COMMAND_FAILED",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            CustomizeError::Adb(err) => err.is_recoverable(),
            _ => true,
        }
    }

    pub fn detail(&self) -> Option<String> {
        match self {
            CustomizeError::Adb(err) => err.detail(),
            _ => None,
        }
    }
}
