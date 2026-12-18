use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adb::{validate_serial, AdbRunner};
use crate::debloat::validate_package_name;

use super::deeplink::escape_shell_single_quoted;
use super::CustomizeError;

const LAUNCHER_TIMEOUT: Duration = Duration::from_secs(10);
const LAUNCHER_STATE_FILE: &str = "launcher_state.json";
const MAX_LAUNCHER_STATE_BYTES: u64 = 64 * 1024;

const STOCK_LAUNCHER_PACKAGES: &[&str] = &[
    "com.google.android.apps.tv.launcherx",
    "com.google.android.tvlauncher",
    "com.google.android.leanbacklauncher",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherApp {
    pub package_name: String,
    pub activity_component: String,
    pub label: String,
    pub is_default: bool,
    pub is_stock: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetLauncherResult {
    pub previous_default: Option<String>,
    pub active_default: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreLauncherResult {
    pub active_default: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct LauncherStateStore {
    /// Maps device serial hash -> previous default `package/activity` component.
    previous_by_device: BTreeMap<String, String>,
}

/// Validates an Android component string (`package/activity`) strictly against shell metacharacters.
pub fn validate_component_name(component: &str) -> Result<String, CustomizeError> {
    let trimmed = component.trim();
    let Some((pkg, activity)) = trimmed.split_once('/') else {
        return Err(CustomizeError::InvalidInput(format!(
            "Invalid component name '{trimmed}': expected 'package/activity'."
        )));
    };
    if activity.contains('/') {
        return Err(CustomizeError::InvalidInput(format!(
            "Invalid component name '{trimmed}': unexpected extra '/'."
        )));
    }
    validate_package_name(pkg).map_err(|e| CustomizeError::InvalidInput(e.to_string()))?;

    let valid_activity = !activity.is_empty()
        && activity.len() <= 240
        && !activity.starts_with('-')
        && activity
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '$'));
    if !valid_activity {
        return Err(CustomizeError::InvalidInput(format!(
            "Invalid activity name in component '{trimmed}'."
        )));
    }
    Ok(trimmed.to_string())
}

/// Extracts valid `package/activity` component strings from `cmd package query-activities/resolve-activity --brief`.
pub fn parse_brief_components(output: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut components = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with("priority=")
            || line.starts_with("name=")
            || line.to_ascii_lowercase().contains("no activity found")
        {
            continue;
        }
        // Take first whitespace token in case extra metadata trails.
        let token = line.split_whitespace().next().unwrap_or("");
        if let Ok(comp) = validate_component_name(token) {
            if seen.insert(comp.clone()) {
                components.push(comp);
            }
        }
    }
    components
}

pub fn is_stock_launcher(package_name: &str) -> bool {
    STOCK_LAUNCHER_PACKAGES.contains(&package_name)
}

pub fn friendly_launcher_label(package_name: &str) -> String {
    match package_name {
        "com.google.android.apps.tv.launcherx" => "Google TV Home".to_string(),
        "com.google.android.tvlauncher" => "Android TV Home".to_string(),
        "com.google.android.leanbacklauncher" => "Leanback Launcher".to_string(),
        "com.spocky.projengmenu" => "Projectivy Launcher".to_string(),
        "me.efesser.flauncher" => "FLauncher".to_string(),
        "com.wolf.firelauncher" | "com.wolf.launcher" => "Wolf Launcher".to_string(),
        "ca.dstudio.atvlauncher.free" | "ca.dstudio.atvlauncher.pro" => "ATV Launcher".to_string(),
        other => other
            .rsplit('.')
            .next()
            .map(|seg| {
                let mut chars = seg.chars();
                match chars.next() {
                    Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                    None => other.to_string(),
                }
            })
            .unwrap_or_else(|| other.to_string()),
    }
}

fn device_key(serial: &str) -> String {
    // Simple deterministic FNV-1a hex key so raw serial/IP isn't stored in launcher_state.json.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in serial.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("dev-{hash:016x}")
}

fn load_state(app_data_dir: &Path) -> LauncherStateStore {
    let path = app_data_dir.join(LAUNCHER_STATE_FILE);
    let Ok(meta) = fs::symlink_metadata(&path) else {
        return LauncherStateStore::default();
    };
    if meta.file_type().is_symlink()
        || !meta.file_type().is_file()
        || meta.len() > MAX_LAUNCHER_STATE_BYTES
    {
        return LauncherStateStore::default();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn rename_with_retry(from: &Path, to: &Path) -> Result<(), std::io::Error> {
    #[cfg(windows)]
    {
        for attempt in 0..5 {
            match fs::rename(from, to) {
                Ok(()) => return Ok(()),
                Err(err) if attempt < 4 && err.kind() == std::io::ErrorKind::PermissionDenied => {
                    std::thread::sleep(Duration::from_millis(25 * (attempt + 1)));
                }
                Err(err) => return Err(err),
            }
        }
    }
    fs::rename(from, to)
}

fn save_state(app_data_dir: &Path, store: &LauncherStateStore) -> Result<(), CustomizeError> {
    fs::create_dir_all(app_data_dir)
        .map_err(|e| CustomizeError::Storage(format!("Failed to create app data dir: {e}")))?;
    let path = app_data_dir.join(LAUNCHER_STATE_FILE);
    let tmp_path = app_data_dir.join(format!(".tmp-launcher-{}.json", Uuid::new_v4()));
    let bytes = serde_json::to_vec_pretty(store)
        .map_err(|e| CustomizeError::Storage(format!("Failed to serialize launcher state: {e}")))?;

    let write_res = (|| -> Result<(), std::io::Error> {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f: File = opts.open(&tmp_path)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        rename_with_retry(&tmp_path, &path)?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(CustomizeError::Storage(format!(
            "Failed to save launcher state: {err}"
        )));
    }
    Ok(())
}

/// Lists all installed `HOME` launcher activities and marks the currently active default.
pub async fn list_launchers(
    runner: &AdbRunner,
    serial: &str,
) -> Result<Vec<LauncherApp>, CustomizeError> {
    let clean_serial = validate_serial(serial)?;
    let query_out = runner
        .shell(
            &clean_serial,
            &[
                "cmd",
                "package",
                "query-activities",
                "--brief",
                "-a",
                "android.intent.action.MAIN",
                "-c",
                "android.intent.category.HOME",
            ],
            LAUNCHER_TIMEOUT,
        )
        .await?;

    let resolve_out = runner
        .shell_allow_nonzero(
            &clean_serial,
            &[
                "cmd",
                "package",
                "resolve-activity",
                "--brief",
                "-a",
                "android.intent.action.MAIN",
                "-c",
                "android.intent.category.HOME",
            ],
            LAUNCHER_TIMEOUT,
        )
        .await?;

    let default_component = parse_brief_components(&resolve_out.stdout)
        .into_iter()
        .next();
    let components = parse_brief_components(&query_out.stdout);

    let mut launchers: Vec<LauncherApp> = components
        .into_iter()
        .map(|component| {
            let pkg = component
                .split_once('/')
                .map(|(p, _)| p.to_string())
                .unwrap_or_else(|| component.clone());
            let is_default = default_component.as_deref() == Some(component.as_str());
            LauncherApp {
                label: friendly_launcher_label(&pkg),
                is_stock: is_stock_launcher(&pkg),
                package_name: pkg,
                activity_component: component,
                is_default,
            }
        })
        .collect();

    launchers.sort_by(|a, b| {
        b.is_default
            .cmp(&a.is_default)
            .then_with(|| a.label.cmp(&b.label))
    });
    Ok(launchers)
}

/// Sets the default `HOME` launcher after persisting the previous default locally.
pub async fn set_default_launcher(
    runner: &AdbRunner,
    serial: &str,
    package_or_component: &str,
    app_data_dir: &Path,
) -> Result<SetLauncherResult, CustomizeError> {
    let clean_serial = validate_serial(serial)?;
    let launchers = list_launchers(runner, &clean_serial).await?;
    let previous_default = launchers
        .iter()
        .find(|l| l.is_default)
        .map(|l| l.activity_component.clone());

    let target_component = if package_or_component.contains('/') {
        let comp = validate_component_name(package_or_component)?;
        // Ensure target is an actual installed HOME activity.
        if !launchers.iter().any(|l| l.activity_component == comp) {
            return Err(CustomizeError::InvalidInput(format!(
                "Launcher component '{comp}' is not an installed HOME activity on this TV."
            )));
        }
        comp
    } else {
        let pkg = validate_package_name(package_or_component)
            .map_err(|e| CustomizeError::InvalidInput(e.to_string()))?;
        launchers
            .iter()
            .find(|l| l.package_name == pkg)
            .map(|l| l.activity_component.clone())
            .ok_or_else(|| {
                CustomizeError::InvalidInput(format!(
                    "Package '{pkg}' does not expose an installed HOME launcher activity."
                ))
            })?
    };

    if let Some(prev) = &previous_default {
        if prev != &target_component {
            let mut store = load_state(app_data_dir);
            store
                .previous_by_device
                .insert(device_key(&clean_serial), prev.clone());
            save_state(app_data_dir, &store)?;
        }
    }

    let quoted_target = escape_shell_single_quoted(&target_component);
    runner
        .shell(
            &clean_serial,
            &["cmd", "package", "set-home-activity", &quoted_target],
            LAUNCHER_TIMEOUT,
        )
        .await?;

    Ok(SetLauncherResult {
        previous_default,
        active_default: target_component,
    })
}

/// Restores the saved previous default launcher, falling back to an installed stock TV launcher.
pub async fn restore_default_launcher(
    runner: &AdbRunner,
    serial: &str,
    app_data_dir: &Path,
) -> Result<RestoreLauncherResult, CustomizeError> {
    let clean_serial = validate_serial(serial)?;
    let launchers = list_launchers(runner, &clean_serial).await?;
    let store = load_state(app_data_dir);
    let saved_prev = store.previous_by_device.get(&device_key(&clean_serial));

    let restore_target = saved_prev
        .filter(|comp| launchers.iter().any(|l| &l.activity_component == *comp))
        .cloned()
        .or_else(|| {
            launchers
                .iter()
                .find(|l| l.is_stock)
                .map(|l| l.activity_component.clone())
        })
        .ok_or_else(|| {
            CustomizeError::CommandFailed(
                "No saved previous launcher or stock TV launcher was found on this device."
                    .to_string(),
            )
        })?;

    let quoted_restore = escape_shell_single_quoted(&restore_target);
    runner
        .shell(
            &clean_serial,
            &["cmd", "package", "set-home-activity", &quoted_restore],
            LAUNCHER_TIMEOUT,
        )
        .await?;

    Ok(RestoreLauncherResult {
        active_default: restore_target,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_component_names_strictly() {
        assert_eq!(
            validate_component_name("com.spocky.projengmenu/.ui.home.MainActivity").unwrap(),
            "com.spocky.projengmenu/.ui.home.MainActivity"
        );
        assert_eq!(
            validate_component_name("com.google.android.apps.tv.launcherx/.HomeActivity").unwrap(),
            "com.google.android.apps.tv.launcherx/.HomeActivity"
        );

        assert!(validate_component_name("com.example.app").is_err());
        assert!(validate_component_name("com.example.app/").is_err());
        assert!(validate_component_name("com.example.app/a/b").is_err());
        assert!(validate_component_name("com.example.app/.Main;id").is_err());
        assert!(validate_component_name("-s/.Main").is_err());
        assert!(validate_component_name("com.example.app/.Main$(whoami)").is_err());
    }

    #[test]
    fn parses_brief_launcher_query_output() {
        let sample = "\
priority=0 preferredOrder=0 match=0x108000 specificIndex=-1 isDefault=true
com.google.android.apps.tv.launcherx/.HomeActivity
priority=0 preferredOrder=0 match=0x108000 specificIndex=-1 isDefault=false
com.spocky.projengmenu/.ui.home.MainActivity
com.spocky.projengmenu/.ui.home.MainActivity
";
        let comps = parse_brief_components(sample);
        assert_eq!(
            comps,
            vec![
                "com.google.android.apps.tv.launcherx/.HomeActivity".to_string(),
                "com.spocky.projengmenu/.ui.home.MainActivity".to_string(),
            ]
        );
    }

    #[test]
    fn maps_friendly_labels_and_stock_flags() {
        assert_eq!(
            friendly_launcher_label("com.spocky.projengmenu"),
            "Projectivy Launcher"
        );
        assert!(!is_stock_launcher("com.spocky.projengmenu"));
        assert!(is_stock_launcher("com.google.android.apps.tv.launcherx"));
        assert!(is_stock_launcher("com.google.android.tvlauncher"));
    }
}
