pub mod backup;
pub mod catalog;
pub mod runner;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::adb::AdbError;

pub use backup::{
    create_debloat_backup, list_debloat_backups, load_debloat_backup, validate_backup_id,
    DebloatBackupFile, DebloatBackupMeta,
};
pub use catalog::{
    load_debloat_catalog, locate_debloat_catalog, DebloatCatalog, DebloatCategory,
    DebloatPackageEntry, RiskLevel,
};
pub use runner::{disable_packages, enable_packages, restore_debloat_backup};

#[derive(Debug, Clone, Error)]
pub enum DebloatError {
    #[error(transparent)]
    Adb(#[from] AdbError),

    #[error("{0}")]
    InvalidInput(String),

    #[error("{0}")]
    ProtectedPackage(String),

    #[error("{0}")]
    CautionConfirmationRequired(String),

    #[error("Debloat catalog error: {0}")]
    Catalog(String),

    #[error("Debloat backup error: {0}")]
    Backup(String),
}

impl DebloatError {
    /// Returns the exact `SCREAMING_SNAKE_CASE` error code defined in `docs/IPC_CONTRACT.md`.
    pub fn error_code_str(&self) -> &'static str {
        match self {
            DebloatError::Adb(err) => err.error_code_str(),
            DebloatError::InvalidInput(_)
            | DebloatError::ProtectedPackage(_)
            | DebloatError::CautionConfirmationRequired(_) => "INVALID_INPUT",
            DebloatError::Catalog(_) | DebloatError::Backup(_) => "STORAGE_ERROR",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            DebloatError::Adb(err) => err.is_recoverable(),
            DebloatError::ProtectedPackage(_) => false,
            _ => true,
        }
    }

    pub fn detail(&self) -> Option<String> {
        match self {
            DebloatError::Adb(err) => err.detail(),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatProgressEvent {
    pub job_id: String,
    pub current_package: String,
    pub completed: usize,
    pub total: usize,
}

pub type DebloatProgressCallback = Arc<dyn Fn(DebloatProgressEvent) + Send + Sync + 'static>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageFailure {
    pub package_name: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageBatchResult {
    pub succeeded: Vec<String>,
    pub failed: Vec<PackageFailure>,
    pub backup_id: Option<String>,
}

/// Validates an Android package name strictly (`^[a-zA-Z][a-zA-Z0-9_]*(\.[a-zA-Z0-9_]+)+$`),
/// plus the special AOSP root package `"android"` so protected-package guards can reject it explicitly.
pub fn validate_package_name(name: &str) -> Result<String, DebloatError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(DebloatError::InvalidInput(
            "Package name cannot be empty.".to_string(),
        ));
    }
    if trimmed.len() > 200 {
        return Err(DebloatError::InvalidInput(
            "Package name exceeds maximum length of 200 characters.".to_string(),
        ));
    }
    if trimmed == "android" {
        return Ok(trimmed.to_string());
    }
    if !trimmed.contains('.') {
        return Err(DebloatError::InvalidInput(format!(
            "Invalid Android package name '{trimmed}': expected reverse-DNS format (e.g. com.example.app)."
        )));
    }
    for segment in trimmed.split('.') {
        let mut chars = segment.chars();
        let Some(first) = chars.next() else {
            return Err(DebloatError::InvalidInput(format!(
                "Invalid Android package name '{trimmed}': empty segment."
            )));
        };
        if !first.is_ascii_alphabetic() {
            return Err(DebloatError::InvalidInput(format!(
                "Invalid Android package name '{trimmed}': segments must start with an ASCII letter."
            )));
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(DebloatError::InvalidInput(format!(
                "Invalid Android package name '{trimmed}': contains disallowed characters."
            )));
        }
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_android_package_names() {
        assert_eq!(
            validate_package_name("com.google.android.feedback").unwrap(),
            "com.google.android.feedback"
        );
        assert_eq!(
            validate_package_name("com.sony.dtv.demomode").unwrap(),
            "com.sony.dtv.demomode"
        );
        assert_eq!(validate_package_name("android").unwrap(), "android");

        assert!(validate_package_name("").is_err());
        assert!(validate_package_name("-rf").is_err());
        assert!(validate_package_name("com.foo;id").is_err());
        assert!(validate_package_name("com.foo$(id)").is_err());
        assert!(validate_package_name("com..foo").is_err());
        assert!(validate_package_name("com.1bad").is_err());
        assert!(validate_package_name("single").is_err());
        assert!(validate_package_name("com.foo bar").is_err());
        assert!(validate_package_name("com.foo\nbar").is_err());
    }
}
