use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::adb::{validate_serial, AdbRunner};

use super::AppsError;

const PM_LIST_TIMEOUT: Duration = Duration::from_secs(15);
pub const MAX_PACKAGE_NAME_LEN: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageRisk {
    Safe,
    Caution,
    Protected,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPackage {
    pub package_name: String,
    pub label: Option<String>,
    pub version_name: Option<String>,
    pub enabled: bool,
    pub is_system: bool,
    pub risk: PackageRisk,
}

/// Optional catalog metadata supplied by the caller so `apps::packages` stays decoupled from `debloat`.
#[derive(Debug, Clone)]
pub struct PackageCatalogHint {
    pub label: String,
    pub risk: PackageRisk,
}

/// Validates a strict Android package name (`^[a-zA-Z][a-zA-Z0-9_]*(\.[a-zA-Z0-9_]+)+$`).
/// Rejects shell metacharacters, leading flags (`-`), whitespace, and oversized strings.
pub fn validate_package_name(name: &str) -> Result<String, AppsError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_PACKAGE_NAME_LEN {
        return Err(AppsError::InvalidInput(format!(
            "Invalid Android package name '{trimmed}'."
        )));
    }
    if trimmed.starts_with('-') {
        return Err(AppsError::InvalidInput(
            "Android package name cannot start with '-'.".to_string(),
        ));
    }

    let segments: Vec<&str> = trimmed.split('.').collect();
    if segments.len() < 2 {
        return Err(AppsError::InvalidInput(format!(
            "Invalid Android package name '{trimmed}' (expected reverse-DNS form)."
        )));
    }

    for (idx, seg) in segments.iter().enumerate() {
        if seg.is_empty() {
            return Err(AppsError::InvalidInput(format!(
                "Invalid Android package name '{trimmed}' (empty segment)."
            )));
        }
        let mut chars = seg.chars();
        let Some(first) = chars.next() else {
            return Err(AppsError::InvalidInput(format!(
                "Invalid Android package name '{trimmed}'."
            )));
        };
        if idx == 0 && !first.is_ascii_alphabetic() {
            return Err(AppsError::InvalidInput(format!(
                "Invalid Android package name '{trimmed}' (must start with a letter)."
            )));
        }
        if idx > 0 && !(first.is_ascii_alphanumeric() || first == '_') {
            return Err(AppsError::InvalidInput(format!(
                "Invalid Android package name '{trimmed}'."
            )));
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(AppsError::InvalidInput(format!(
                "Invalid Android package name '{trimmed}'."
            )));
        }
    }

    Ok(trimmed.to_string())
}

/// Parses `pm list packages` output (`package:com.foo.bar` or `package:/path=com.foo.bar`).
pub fn parse_pm_list_packages(output: &str) -> Vec<String> {
    let mut pkgs = BTreeSet::new();

    for raw_line in output.lines() {
        let line = raw_line.trim();
        let Some(rest) = line.strip_prefix("package:") else {
            continue;
        };
        let pkg = rest.rsplit('=').next().unwrap_or(rest).trim();
        if !pkg.is_empty() && !pkg.contains(char::is_whitespace) {
            pkgs.insert(pkg.to_string());
        }
    }

    pkgs.into_iter().collect()
}

/// Lists installed packages on the TV using discrete `pm list packages` calls (no shell interpolation).
pub async fn list_installed_packages(
    runner: &AdbRunner,
    serial: &str,
    include_disabled: bool,
    catalog_hints: Option<&BTreeMap<String, PackageCatalogHint>>,
) -> Result<Vec<InstalledPackage>, AppsError> {
    let clean_serial = validate_serial(serial)?;

    let (system_res, user_res, disabled_res) = tokio::join!(
        runner.shell(
            &clean_serial,
            &["pm", "list", "packages", "-s"],
            PM_LIST_TIMEOUT
        ),
        runner.shell(
            &clean_serial,
            &["pm", "list", "packages", "-3"],
            PM_LIST_TIMEOUT
        ),
        runner.shell(
            &clean_serial,
            &["pm", "list", "packages", "-d"],
            PM_LIST_TIMEOUT
        ),
    );

    let system_set: BTreeSet<String> = parse_pm_list_packages(&system_res?.stdout)
        .into_iter()
        .collect();
    let user_set: BTreeSet<String> = parse_pm_list_packages(&user_res?.stdout)
        .into_iter()
        .collect();
    let disabled_set: BTreeSet<String> = parse_pm_list_packages(&disabled_res?.stdout)
        .into_iter()
        .collect();

    let mut all_names: BTreeSet<String> = BTreeSet::new();
    all_names.extend(system_set.iter().cloned());
    all_names.extend(user_set.iter().cloned());
    if include_disabled {
        all_names.extend(disabled_set.iter().cloned());
    }

    let mut result = Vec::with_capacity(all_names.len());
    for package_name in all_names {
        let enabled = !disabled_set.contains(&package_name);
        if !include_disabled && !enabled {
            continue;
        }
        let is_system = system_set.contains(&package_name);
        let (label, risk) = match catalog_hints.and_then(|h| h.get(&package_name)) {
            Some(hint) => (Some(hint.label.clone()), hint.risk),
            None => (None, PackageRisk::Unknown),
        };

        result.push(InstalledPackage {
            package_name,
            label,
            version_name: None,
            enabled,
            is_system,
            risk,
        });
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_android_package_names_strictly() {
        assert_eq!(
            validate_package_name("com.google.android.tv").unwrap(),
            "com.google.android.tv"
        );
        assert_eq!(
            validate_package_name("org.jellyfin.androidtv").unwrap(),
            "org.jellyfin.androidtv"
        );
        assert_eq!(
            validate_package_name("com.example.app_v2").unwrap(),
            "com.example.app_v2"
        );

        assert!(validate_package_name("").is_err());
        assert!(validate_package_name("android").is_err());
        assert!(validate_package_name("-f.com.evil").is_err());
        assert!(validate_package_name("com.foo;reboot").is_err());
        assert!(validate_package_name("com.foo..bar").is_err());
        assert!(validate_package_name("123.foo.bar").is_err());
        assert!(validate_package_name("com.foo bar").is_err());
        assert!(validate_package_name(&format!("a.{}", "b".repeat(MAX_PACKAGE_NAME_LEN))).is_err());
    }

    #[test]
    fn parses_pm_list_packages_formats() {
        let output = "\
package:com.android.systemui
package:/data/app/~~xyz/org.jellyfin.androidtv-1/base.apk=org.jellyfin.androidtv
package:com.google.android.tv
not-a-package-line
package:
";
        let pkgs = parse_pm_list_packages(output);
        assert_eq!(
            pkgs,
            vec![
                "com.android.systemui",
                "com.google.android.tv",
                "org.jellyfin.androidtv"
            ]
        );
    }
}
