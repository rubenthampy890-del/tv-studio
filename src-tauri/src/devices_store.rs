use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::adb::{validate_host, validate_port, ConnectionMode};

pub const DEVICES_FILENAME: &str = "devices.json";
const MAX_NICKNAME_LEN: usize = 80;
const MAX_DEVICES_FILE_BYTES: u64 = 1024 * 1024; // 1 MiB

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedDevice {
    pub id: String,
    pub nickname: String,
    pub host: String,
    pub port: u16,
    pub last_mode: ConnectionMode,
    pub model: Option<String>,
    pub last_seen_iso: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDeviceRequest {
    pub nickname: String,
    pub host: String,
    pub port: u16,
    pub last_mode: ConnectionMode,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Error)]
pub enum StoreError {
    #[error("{0}")]
    InvalidInput(String),

    #[error("Saved device not found: {0}")]
    NotFound(String),

    #[error("Storage I/O error: {0}")]
    Io(String),

    #[error("Storage JSON error: {0}")]
    Serialization(String),
}

impl StoreError {
    pub fn error_code_str(&self) -> &'static str {
        match self {
            StoreError::InvalidInput(_) => "INVALID_INPUT",
            StoreError::NotFound(_) | StoreError::Io(_) | StoreError::Serialization(_) => {
                "STORAGE_ERROR"
            }
        }
    }
}

/// Thread-safe JSON store for saved TV devices using atomic write (temp file + rename).
pub struct DevicesStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl DevicesStore {
    /// Creates a store persisting to `<app_data_dir>/devices.json`.
    pub fn new(app_data_dir: impl AsRef<Path>) -> Self {
        Self::from_path(app_data_dir.as_ref().join(DEVICES_FILENAME))
    }

    /// Creates a store pointing directly at a specific JSON file path (useful for tests).
    pub fn from_path(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn list(&self) -> Result<Vec<SavedDevice>, StoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| StoreError::Io("Devices store lock poisoned.".to_string()))?;
        self.read_unlocked()
    }

    pub fn get(&self, id: &str) -> Result<Option<SavedDevice>, StoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| StoreError::Io("Devices store lock poisoned.".to_string()))?;
        let devices = self.read_unlocked()?;
        Ok(devices.into_iter().find(|d| d.id == id))
    }

    /// Upserts a saved device matching `(host, port)`, preserving its `id` if already present.
    pub fn upsert(&self, request: SaveDeviceRequest) -> Result<SavedDevice, StoreError> {
        let nickname = validate_nickname(&request.nickname)?;
        let host =
            validate_host(&request.host).map_err(|e| StoreError::InvalidInput(e.to_string()))?;
        let port =
            validate_port(request.port).map_err(|e| StoreError::InvalidInput(e.to_string()))?;
        let now_iso = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
        let incoming_model = request
            .model
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty());

        let _guard = self
            .lock
            .lock()
            .map_err(|_| StoreError::Io("Devices store lock poisoned.".to_string()))?;
        let mut devices = self.read_unlocked()?;

        let saved = if let Some(existing) = devices
            .iter_mut()
            .find(|d| d.host == host && d.port == port)
        {
            existing.nickname = nickname;
            existing.last_mode = request.last_mode;
            if incoming_model.is_some() {
                existing.model = incoming_model;
            }
            existing.last_seen_iso = now_iso;
            existing.clone()
        } else {
            let created = SavedDevice {
                id: Uuid::new_v4().to_string(),
                nickname,
                host,
                port,
                last_mode: request.last_mode,
                model: incoming_model,
                last_seen_iso: now_iso,
            };
            devices.push(created.clone());
            created
        };

        self.write_atomic_unlocked(&devices)?;
        Ok(saved)
    }

    pub fn update_nickname(&self, id: &str, nickname: &str) -> Result<SavedDevice, StoreError> {
        let clean_name = validate_nickname(nickname)?;
        let _guard = self
            .lock
            .lock()
            .map_err(|_| StoreError::Io("Devices store lock poisoned.".to_string()))?;
        let mut devices = self.read_unlocked()?;

        let Some(existing) = devices.iter_mut().find(|d| d.id == id) else {
            return Err(StoreError::NotFound(id.to_string()));
        };
        existing.nickname = clean_name;
        let updated = existing.clone();

        self.write_atomic_unlocked(&devices)?;
        Ok(updated)
    }

    pub fn remove(&self, id: &str) -> Result<bool, StoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| StoreError::Io("Devices store lock poisoned.".to_string()))?;
        let mut devices = self.read_unlocked()?;
        let before = devices.len();
        devices.retain(|d| d.id != id);
        if devices.len() == before {
            return Ok(false);
        }
        self.write_atomic_unlocked(&devices)?;
        Ok(true)
    }

    /// Updates `last_seen_iso`, `last_mode`, and optional `model` for an existing saved `(host, port)`.
    pub fn touch_last_seen(
        &self,
        host: &str,
        port: u16,
        mode: ConnectionMode,
        model: Option<&str>,
    ) -> Result<Option<SavedDevice>, StoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| StoreError::Io("Devices store lock poisoned.".to_string()))?;
        let mut devices = self.read_unlocked()?;

        let Some(existing) = devices
            .iter_mut()
            .find(|d| d.host == host && d.port == port)
        else {
            return Ok(None);
        };

        existing.last_mode = mode;
        if let Some(m) = model.map(str::trim).filter(|m| !m.is_empty()) {
            existing.model = Some(m.to_string());
        }
        existing.last_seen_iso = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
        let updated = existing.clone();

        self.write_atomic_unlocked(&devices)?;
        Ok(Some(updated))
    }

    fn read_unlocked(&self) -> Result<Vec<SavedDevice>, StoreError> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let meta = fs::symlink_metadata(&self.path)
            .map_err(|e| StoreError::Io(format!("Failed to stat {}: {e}", self.path.display())))?;
        if !meta.is_file() {
            return Err(StoreError::Io(format!(
                "Refusing to read non-regular file {}.",
                self.path.display()
            )));
        }
        if meta.len() > MAX_DEVICES_FILE_BYTES {
            return Err(StoreError::Io(format!(
                "Devices store {} exceeds the 1 MiB safety limit.",
                self.path.display()
            )));
        }
        let raw = fs::read_to_string(&self.path)
            .map_err(|e| StoreError::Io(format!("Failed to read {}: {e}", self.path.display())))?;
        if raw.trim().is_empty() {
            return Ok(Vec::new());
        }
        serde_json::from_str(&raw).map_err(|e| {
            StoreError::Serialization(format!("Invalid JSON in {}: {e}", self.path.display()))
        })
    }

    fn write_atomic_unlocked(&self, devices: &[SavedDevice]) -> Result<(), StoreError> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| StoreError::Io("Invalid devices.json path (no parent dir).".into()))?;
        fs::create_dir_all(parent).map_err(|e| {
            StoreError::Io(format!(
                "Failed to create directory {}: {e}",
                parent.display()
            ))
        })?;

        let json = serde_json::to_vec_pretty(devices)
            .map_err(|e| StoreError::Serialization(format!("Failed to serialize devices: {e}")))?;

        let tmp_path = parent.join(format!(".devices.{}.tmp", Uuid::new_v4()));
        let write_result = (|| -> std::io::Result<()> {
            let mut opts = OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut file = opts.open(&tmp_path)?;
            file.write_all(&json)?;
            file.sync_all()?;
            drop(file);
            rename_with_retry(&tmp_path, &self.path)?;
            Ok(())
        })();

        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(StoreError::Io(format!(
                "Failed to write {}: {err}",
                self.path.display()
            )));
        }

        Ok(())
    }
}

/// Performs `fs::rename` with tiny bounded retries on Windows transient file-sharing/AV locks.
fn rename_with_retry(src: &Path, dst: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let mut last_err = None;
        for delay_ms in [15u64, 40, 80, 150] {
            match fs::rename(src, dst) {
                Ok(()) => return Ok(()),
                Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
                    last_err = Some(err);
                    std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                }
                Err(err) => return Err(err),
            }
        }
        return fs::rename(src, dst).or_else(|e| Err(last_err.unwrap_or(e)));
    }
    #[cfg(not(windows))]
    {
        fs::rename(src, dst)
    }
}

pub fn validate_nickname(nickname: &str) -> Result<String, StoreError> {
    let trimmed = nickname.trim();
    if trimmed.is_empty() {
        return Err(StoreError::InvalidInput(
            "Device nickname cannot be empty.".to_string(),
        ));
    }
    if trimmed.chars().count() > MAX_NICKNAME_LEN {
        return Err(StoreError::InvalidInput(format!(
            "Device nickname must be {MAX_NICKNAME_LEN} characters or fewer."
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(StoreError::InvalidInput(
            "Device nickname contains invalid control characters.".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store_path(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tv_studio_store_{label}_{}", Uuid::new_v4()));
        dir.join(DEVICES_FILENAME)
    }

    #[test]
    fn round_trips_upsert_rename_touch_and_remove() {
        let path = temp_store_path("roundtrip");
        let store = DevicesStore::from_path(path.clone());

        assert!(store.list().unwrap().is_empty());

        let first = store
            .upsert(SaveDeviceRequest {
                nickname: "Living Room TV".into(),
                host: "192.168.1.50".into(),
                port: 5555,
                last_mode: ConnectionMode::LegacyTcp,
                model: Some("Chromecast".into()),
            })
            .unwrap();
        assert_eq!(first.nickname, "Living Room TV");
        assert_eq!(store.list().unwrap().len(), 1);

        // Upserting same (host, port) preserves ID and keeps model if omitted.
        let updated = store
            .upsert(SaveDeviceRequest {
                nickname: "Main TV".into(),
                host: " 192.168.1.50 ".into(),
                port: 5555,
                last_mode: ConnectionMode::WirelessTls,
                model: None,
            })
            .unwrap();
        assert_eq!(updated.id, first.id);
        assert_eq!(updated.nickname, "Main TV");
        assert_eq!(updated.last_mode, ConnectionMode::WirelessTls);
        assert_eq!(updated.model.as_deref(), Some("Chromecast"));
        assert_eq!(store.list().unwrap().len(), 1);

        // Rename works
        let renamed = store.update_nickname(&first.id, "Den TV").unwrap();
        assert_eq!(renamed.nickname, "Den TV");

        // Touch updates last_seen & model
        let touched = store
            .touch_last_seen(
                "192.168.1.50",
                5555,
                ConnectionMode::LegacyTcp,
                Some("Chromecast 4K"),
            )
            .unwrap()
            .unwrap();
        assert_eq!(touched.model.as_deref(), Some("Chromecast 4K"));

        // Verify persisted JSON uses camelCase keys per IPC_CONTRACT.md
        let raw_json = fs::read_to_string(&path).unwrap();
        assert!(raw_json.contains("\"lastMode\""));
        assert!(raw_json.contains("\"lastSeenIso\""));

        // Remove returns true then false
        assert!(store.remove(&first.id).unwrap());
        assert!(!store.remove(&first.id).unwrap());
        assert!(store.list().unwrap().is_empty());

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn rejects_invalid_inputs() {
        let path = temp_store_path("invalid");
        let store = DevicesStore::from_path(path.clone());

        assert!(store
            .upsert(SaveDeviceRequest {
                nickname: "   ".into(),
                host: "192.168.1.10".into(),
                port: 5555,
                last_mode: ConnectionMode::LegacyTcp,
                model: None,
            })
            .is_err());

        assert!(store
            .upsert(SaveDeviceRequest {
                nickname: "TV".into(),
                host: "192.168.1.10".into(),
                port: 0,
                last_mode: ConnectionMode::LegacyTcp,
                model: None,
            })
            .is_err());

        assert!(store.update_nickname("missing", "Valid Name").is_err());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
