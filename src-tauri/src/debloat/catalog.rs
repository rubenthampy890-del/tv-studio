use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::DebloatError;

pub const DEBLOAT_CATALOG_ENV_VAR: &str = "TVSTUDIO_DEBLOAT_CATALOG";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Safe,
    Caution,
    Protected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatCategory {
    pub id: String,
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatPackageEntry {
    pub package_id: String,
    pub label: String,
    pub category: String,
    pub vendor: String,
    pub risk: RiskLevel,
    pub description: String,
    pub impact: String,
    pub reversible: bool,
    pub requires_fallback_launcher: bool,
    pub recommended_command: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatCatalog {
    pub schema_version: u32,
    pub updated_at: String,
    pub default_action: String,
    pub disable_command_template: String,
    pub restore_command_template: String,
    pub safety_notes: Vec<String>,
    pub categories: Vec<DebloatCategory>,
    pub packages: Vec<DebloatPackageEntry>,
}

impl DebloatCatalog {
    pub fn entry_for(&self, package_id: &str) -> Option<&DebloatPackageEntry> {
        self.packages.iter().find(|p| p.package_id == package_id)
    }

    pub fn risk_of(&self, package_id: &str) -> Option<RiskLevel> {
        self.entry_for(package_id).map(|p| p.risk)
    }
}

/// Locates `resources/catalogs/debloat.json` via env var, bundled resource dir,
/// executable dir, or local repository dev paths.
pub fn locate_debloat_catalog(resource_dir: Option<&Path>) -> Result<PathBuf, DebloatError> {
    if let Ok(env_val) = std::env::var(DEBLOAT_CATALOG_ENV_VAR) {
        let trimmed = env_val.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if path.is_file() {
                return Ok(path);
            }
            return Err(DebloatError::Catalog(format!(
                "{DEBLOAT_CATALOG_ENV_VAR} points to missing file '{}'",
                path.display()
            )));
        }
    }

    let mut candidates = Vec::new();
    if let Some(dir) = resource_dir {
        candidates.push(dir.join("resources").join("catalogs").join("debloat.json"));
        candidates.push(dir.join("catalogs").join("debloat.json"));
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(
                exe_dir
                    .join("resources")
                    .join("catalogs")
                    .join("debloat.json"),
            );
            candidates.push(exe_dir.join("catalogs").join("debloat.json"));
        }
    }

    #[cfg(debug_assertions)]
    {
        candidates.push(PathBuf::from("resources/catalogs/debloat.json"));
        candidates.push(PathBuf::from("../resources/catalogs/debloat.json"));
    }

    for candidate in candidates {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    Err(DebloatError::Catalog(
        "Unable to locate resources/catalogs/debloat.json.".to_string(),
    ))
}

/// Loads and parses `debloat.json`.
pub fn load_debloat_catalog(resource_dir: Option<&Path>) -> Result<DebloatCatalog, DebloatError> {
    let path = locate_debloat_catalog(resource_dir)?;
    let contents = fs::read_to_string(&path).map_err(|err| {
        DebloatError::Catalog(format!(
            "Failed to read catalog '{}': {err}",
            path.display()
        ))
    })?;
    serde_json::from_str(&contents).map_err(|err| {
        DebloatError::Catalog(format!(
            "Failed to parse catalog '{}': {err}",
            path.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_repository_debloat_catalog() {
        let catalog = load_debloat_catalog(None).expect("debloat.json should load in dev tests");
        assert!(catalog.schema_version >= 1);
        assert!(!catalog.packages.is_empty());
        assert_eq!(catalog.risk_of("android"), Some(RiskLevel::Protected));
        assert_eq!(
            catalog.risk_of("com.google.android.tvlauncher"),
            Some(RiskLevel::Protected)
        );
        assert_eq!(
            catalog.risk_of("com.google.android.feedback"),
            Some(RiskLevel::Safe)
        );
        assert_eq!(
            catalog.risk_of("com.google.android.tvrecommendations"),
            Some(RiskLevel::Caution)
        );
    }
}
