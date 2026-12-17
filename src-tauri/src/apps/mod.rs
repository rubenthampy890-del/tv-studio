pub mod apk;
pub mod hub;
pub mod optimizer;
pub mod packages;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::adb::AdbError;

pub use apk::{
    check_abi_compatibility, inspect_apk_abis_from_file, inspect_local_apk, install_local_apk,
    validate_local_apk_path, ApkInstallResult, ApkPreflightInfo, MAX_APK_FILE_SIZE_BYTES,
};
pub use hub::{
    check_app_hub_updates, download_and_install_app, fetch_app_hub_catalog, match_release_asset,
    validate_download_url, validate_github_repo_slug, verify_sha256_hex, AppHubAssetInfo,
    AppHubCatalog, AppHubEntry, AppHubReleaseInfo, AssetMatching, ALLOWED_DOWNLOAD_HOSTS,
    MAX_APK_DOWNLOAD_BYTES,
};
pub use optimizer::{
    get_animation_scales, parse_scale_value, set_animation_scales, trim_caches,
    validate_animation_scale, AnimationScales, TrimCachesResult,
};
pub use packages::{
    list_installed_packages, parse_pm_list_packages, validate_package_name, InstalledPackage,
    PackageRisk,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallPhase {
    Downloading,
    Verifying,
    Installing,
    Done,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgressEvent {
    pub job_id: String,
    pub phase: InstallPhase,
    pub progress_percent: Option<f32>,
    pub message: String,
}

pub type InstallProgressCallback = Arc<dyn Fn(InstallProgressEvent) + Send + Sync + 'static>;

#[derive(Debug, Clone, Error)]
pub enum AppsError {
    #[error(transparent)]
    Adb(#[from] AdbError),

    #[error("{0}")]
    InvalidInput(String),

    #[error("{0}")]
    IncompatibleAbi(String),

    #[error("{0}")]
    IntegrityCheckFailed(String),

    #[error("{0}")]
    Network(String),

    #[error("{0}")]
    Catalog(String),

    #[error("{0}")]
    Storage(String),

    #[error("{0}")]
    InstallFailed(String),
}

impl AppsError {
    /// Returns the exact `SCREAMING_SNAKE_CASE` error code defined in `docs/IPC_CONTRACT.md`.
    pub fn error_code_str(&self) -> &'static str {
        match self {
            AppsError::Adb(err) => err.error_code_str(),
            AppsError::InvalidInput(_) => "INVALID_INPUT",
            AppsError::IncompatibleAbi(_)
            | AppsError::IntegrityCheckFailed(_)
            | AppsError::InstallFailed(_) => "ADB_COMMAND_FAILED",
            AppsError::Network(_) => "CONNECTION_FAILED",
            AppsError::Catalog(_) | AppsError::Storage(_) => "STORAGE_ERROR",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            AppsError::Adb(err) => err.is_recoverable(),
            AppsError::InvalidInput(_)
            | AppsError::IncompatibleAbi(_)
            | AppsError::IntegrityCheckFailed(_)
            | AppsError::Network(_)
            | AppsError::Catalog(_)
            | AppsError::Storage(_)
            | AppsError::InstallFailed(_) => true,
        }
    }
}
