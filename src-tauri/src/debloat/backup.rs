use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adb::AdbRunner;

use super::DebloatError;

const PM_LIST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_BACKUP_ID_LEN: usize = 80;
const MAX_LABEL_LEN: usize = 80;
const MAX_BACKUP_FILE_BYTES: u64 = 4 * 1024 * 1024; // 4 MiB

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatBackupMeta {
    pub id: String,
    pub serial: String,
    pub label: String,
    pub created_at_iso: String,
    pub enabled_count: usize,
    pub disabled_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatBackupFile {
    pub id: String,
    pub serial: String,
    pub label: String,
    pub created_at_iso: String,
    pub disabled_packages: Vec<String>,
    pub enabled_packages: Vec<String>,
}

impl DebloatBackupFile {
    pub fn meta(&self) -> DebloatBackupMeta {
        DebloatBackupMeta {
            id: self.id.clone(),
            serial: self.serial.clone(),
            label: self.label.clone(),
            created_at_iso: self.created_at_iso.clone(),
            enabled_count: self.enabled_packages.len(),
            disabled_count: self.disabled_packages.len(),
        }
    }
}

/// Validates a backup ID strictly (`^[a-zA-Z0-9_-]{1,80}$`) to prevent path traversal.
pub fn validate_backup_id(backup_id: &str) -> Result<String, DebloatError> {
    if backup_id.is_empty() || backup_id.len() > MAX_BACKUP_ID_LEN {
        return Err(DebloatError::InvalidInput(format!(
            "Backup ID must be between 1 and {MAX_BACKUP_ID_LEN} characters."
        )));
    }
    if !backup_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(DebloatError::InvalidInput(
            "Backup ID may contain only ASCII letters, digits, '_' and '-'.".to_string(),
        ));
    }
    Ok(backup_id.to_string())
}

/// Resolves and containment-checks a backup JSON path inside `backups_dir`.
/// Rejects symlinks and any path escaping `backups_dir`.
pub fn resolve_backup_path(
    backups_dir: &Path,
    backup_id: &str,
    must_exist: bool,
) -> Result<PathBuf, DebloatError> {
    let clean_id = validate_backup_id(backup_id)?;
    let file_name = format!("{clean_id}.json");

    if !must_exist {
        fs::create_dir_all(backups_dir).map_err(|err| {
            DebloatError::Backup(format!(
                "Failed to create backups directory '{}': {err}",
                backups_dir.display()
            ))
        })?;
    }

    let canonical_dir = fs::canonicalize(backups_dir).map_err(|err| {
        DebloatError::Backup(format!(
            "Backups directory '{}' is not accessible: {err}",
            backups_dir.display()
        ))
    })?;

    let candidate = canonical_dir.join(file_name);

    if let Ok(meta) = fs::symlink_metadata(&candidate) {
        if meta.file_type().is_symlink() {
            return Err(DebloatError::Backup(format!(
                "Refusing to access symlink backup file '{clean_id}'."
            )));
        }
        let canonical_file = fs::canonicalize(&candidate)
            .map_err(|err| DebloatError::Backup(format!("Failed to resolve backup path: {err}")))?;
        if !canonical_file.starts_with(&canonical_dir) {
            return Err(DebloatError::InvalidInput(
                "Backup path escapes backups directory.".to_string(),
            ));
        }
        return Ok(canonical_file);
    }

    if must_exist {
        return Err(DebloatError::Backup(format!(
            "Backup snapshot '{clean_id}' not found."
        )));
    }

    if !candidate.starts_with(&canonical_dir) {
        return Err(DebloatError::InvalidInput(
            "Backup path escapes backups directory.".to_string(),
        ));
    }

    Ok(candidate)
}

/// Parses `pm list packages` output lines (`package:com.example.app`) into sorted unique package names.
pub fn parse_pm_list_packages(output: &str) -> Vec<String> {
    let mut set = BTreeSet::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("package:") {
            let pkg = rest.trim();
            if !pkg.is_empty() {
                set.insert(pkg.to_string());
            }
        }
    }
    set.into_iter().collect()
}

fn sanitize_label(label: Option<&str>) -> Result<String, DebloatError> {
    let raw = label.unwrap_or("Manual Snapshot").trim();
    if raw.is_empty() {
        return Ok("Manual Snapshot".to_string());
    }
    if raw.len() > MAX_LABEL_LEN {
        return Err(DebloatError::InvalidInput(format!(
            "Backup label cannot exceed {MAX_LABEL_LEN} characters."
        )));
    }
    if raw.chars().any(|c| c.is_control()) {
        return Err(DebloatError::InvalidInput(
            "Backup label cannot contain control characters.".to_string(),
        ));
    }
    Ok(raw.to_string())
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

fn write_json_atomic(path: &Path, json_bytes: &[u8]) -> Result<(), DebloatError> {
    let parent = path
        .parent()
        .ok_or_else(|| DebloatError::Backup("Backup path has no parent directory.".to_string()))?;
    let tmp_path = parent.join(format!(".tmp-{}.json", Uuid::new_v4()));

    let write_res = (|| -> Result<(), std::io::Error> {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file: File = opts.open(&tmp_path)?;
        file.write_all(json_bytes)?;
        file.sync_all()?;
        drop(file);
        rename_with_retry(&tmp_path, path)?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(DebloatError::Backup(format!(
            "Failed to write backup snapshot atomically: {err}"
        )));
    }

    Ok(())
}

/// Persists a `DebloatBackupFile` atomically into `backups_dir`.
pub fn save_backup_file(
    backups_dir: &Path,
    backup: &DebloatBackupFile,
) -> Result<DebloatBackupMeta, DebloatError> {
    let path = resolve_backup_path(backups_dir, &backup.id, false)?;
    let bytes = serde_json::to_vec_pretty(backup)
        .map_err(|err| DebloatError::Backup(format!("Failed to serialize backup: {err}")))?;
    write_json_atomic(&path, &bytes)?;
    Ok(backup.meta())
}

/// Queries the TV's currently enabled and disabled package lists and saves an atomic JSON backup.
pub async fn create_debloat_backup(
    runner: &AdbRunner,
    serial: &str,
    label: Option<&str>,
    backups_dir: &Path,
) -> Result<DebloatBackupMeta, DebloatError> {
    let clean_label = sanitize_label(label)?;
    let enabled_out = runner
        .shell(serial, &["pm", "list", "packages", "-e"], PM_LIST_TIMEOUT)
        .await?;
    let disabled_out = runner
        .shell(serial, &["pm", "list", "packages", "-d"], PM_LIST_TIMEOUT)
        .await?;

    let enabled_packages = parse_pm_list_packages(&enabled_out.stdout);
    let disabled_packages = parse_pm_list_packages(&disabled_out.stdout);

    if enabled_packages.is_empty() && disabled_packages.is_empty() {
        return Err(DebloatError::Backup(
            "Device returned an empty package list; refusing to save an empty backup snapshot."
                .to_string(),
        ));
    }

    let now = Utc::now();
    let short_id = &Uuid::new_v4().simple().to_string()[..8];
    let id = format!("backup-{}-{short_id}", now.format("%Y%m%d-%H%M%S"));

    let backup = DebloatBackupFile {
        id,
        serial: serial.to_string(),
        label: clean_label,
        created_at_iso: now.to_rfc3339_opts(SecondsFormat::Secs, true),
        disabled_packages,
        enabled_packages,
    };

    save_backup_file(backups_dir, &backup)
}

/// Lists saved backup snapshots (newest first), optionally filtered by TV serial.
pub fn list_debloat_backups(
    backups_dir: &Path,
    serial_filter: Option<&str>,
) -> Result<Vec<DebloatBackupMeta>, DebloatError> {
    if !backups_dir.exists() {
        return Ok(Vec::new());
    }

    let mut items = Vec::new();
    let entries = fs::read_dir(backups_dir).map_err(|err| {
        DebloatError::Backup(format!(
            "Failed to read backups directory '{}': {err}",
            backups_dir.display()
        ))
    })?;

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink()
            || !meta.file_type().is_file()
            || meta.len() > MAX_BACKUP_FILE_BYTES
        {
            continue;
        }
        let Ok(stem) = entry.file_name().into_string() else {
            continue;
        };
        if stem.starts_with(".tmp-") {
            continue;
        }
        let Ok(contents) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_str::<DebloatBackupFile>(&contents) else {
            continue;
        };
        if let Some(filter) = serial_filter {
            if parsed.serial != filter {
                continue;
            }
        }
        items.push(parsed.meta());
    }

    items.sort_by(|a, b| b.created_at_iso.cmp(&a.created_at_iso));
    Ok(items)
}

/// Loads a specific backup snapshot by validated ID.
pub fn load_debloat_backup(
    backups_dir: &Path,
    backup_id: &str,
) -> Result<DebloatBackupFile, DebloatError> {
    let path = resolve_backup_path(backups_dir, backup_id, true)?;
    let meta = fs::symlink_metadata(&path)
        .map_err(|err| DebloatError::Backup(format!("Failed to stat backup snapshot: {err}")))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(DebloatError::Backup(
            "Backup snapshot must be a regular file.".to_string(),
        ));
    }
    if meta.len() > MAX_BACKUP_FILE_BYTES {
        return Err(DebloatError::Backup(
            "Backup snapshot exceeds the 4 MiB safety limit.".to_string(),
        ));
    }
    let contents = fs::read_to_string(&path)
        .map_err(|err| DebloatError::Backup(format!("Failed to read backup snapshot: {err}")))?;
    serde_json::from_str(&contents)
        .map_err(|err| DebloatError::Backup(format!("Backup snapshot JSON is corrupted: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_backup_ids_and_blocks_traversal() {
        assert_eq!(
            validate_backup_id("backup-20261220-120000-ab12cd34").unwrap(),
            "backup-20261220-120000-ab12cd34"
        );
        assert_eq!(validate_backup_id("snap_1").unwrap(), "snap_1");

        assert!(validate_backup_id("").is_err());
        assert!(validate_backup_id("../etc/passwd").is_err());
        assert!(validate_backup_id("..\\secret").is_err());
        assert!(validate_backup_id("a/b").is_err());
        assert!(validate_backup_id("backup.json").is_err());
        assert!(validate_backup_id("backup with space").is_err());
        assert!(validate_backup_id(&"a".repeat(81)).is_err());
    }

    #[test]
    fn parses_pm_list_packages_sorted_and_deduped() {
        let out = "package:com.b.app\npackage:com.a.app\npackage:com.b.app\nnoise line\n";
        assert_eq!(
            parse_pm_list_packages(out),
            vec!["com.a.app".to_string(), "com.b.app".to_string()]
        );
    }

    #[test]
    fn saves_lists_and_loads_backups_atomically() {
        let dir = std::env::temp_dir().join(format!("tvstudio-backup-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();

        let backup = DebloatBackupFile {
            id: "backup-20261220-101010-12345678".into(),
            serial: "192.168.1.50:5555".into(),
            label: "Before Debloat".into(),
            created_at_iso: "2026-12-20T10:10:10Z".into(),
            disabled_packages: vec!["com.sony.dtv.demomode".into()],
            enabled_packages: vec!["com.google.android.feedback".into()],
        };

        let meta = save_backup_file(&dir, &backup).unwrap();
        assert_eq!(meta.enabled_count, 1);
        assert_eq!(meta.disabled_count, 1);

        let listed = list_debloat_backups(&dir, Some("192.168.1.50:5555")).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, backup.id);

        assert!(list_debloat_backups(&dir, Some("other:5555"))
            .unwrap()
            .is_empty());

        let loaded = load_debloat_backup(&dir, &backup.id).unwrap();
        assert_eq!(loaded.enabled_packages, backup.enabled_packages);
        assert_eq!(loaded.disabled_packages, backup.disabled_packages);

        // Traversal rejected even if directory exists
        assert!(load_debloat_backup(&dir, "../backup").is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
