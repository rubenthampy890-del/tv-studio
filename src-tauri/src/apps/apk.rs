use std::collections::BTreeSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zip::ZipArchive;

use crate::adb::{validate_serial, AdbRunner};

use super::{AppsError, InstallPhase, InstallProgressCallback, InstallProgressEvent};

pub const MAX_APK_FILE_SIZE_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB
pub const MAX_ZIP_ENTRIES: usize = 50_000;
const INSTALL_TIMEOUT: Duration = Duration::from_secs(180);
const TRIM_TIMEOUT: Duration = Duration::from_secs(30);

const KNOWN_ANDROID_ABIS: &[&str] = &[
    "arm64-v8a",
    "armeabi-v7a",
    "armeabi",
    "x86_64",
    "x86",
    "mips64",
    "mips",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApkPreflightInfo {
    pub file_name: String,
    pub file_size_bytes: u64,
    pub detected_abis: Vec<String>,
    pub compatible: bool,
    pub compatibility_note: String,
    pub will_trim_caches: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApkInstallResult {
    pub installed: bool,
    pub package_name: Option<String>,
    pub trimmed_caches: bool,
    pub preflight: ApkPreflightInfo,
    pub message: String,
}

/// Validates that `file_path` is an existing regular `.apk` file within safe size limits.
/// Returns `(canonical_path, file_name, size_bytes)`.
pub fn validate_local_apk_path(file_path: &Path) -> Result<(PathBuf, String, u64), AppsError> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    if ext.as_deref() != Some("apk") {
        return Err(AppsError::InvalidInput(
            "Only .apk files can be inspected or sideloaded.".to_string(),
        ));
    }

    let canonical = fs::canonicalize(file_path).map_err(|e| {
        AppsError::InvalidInput(format!(
            "APK file not accessible ({}): {e}",
            file_path.display()
        ))
    })?;
    let meta = fs::metadata(&canonical)
        .map_err(|e| AppsError::InvalidInput(format!("Unable to read APK metadata: {e}")))?;
    if !meta.is_file() {
        return Err(AppsError::InvalidInput(
            "APK path must point to a regular file.".to_string(),
        ));
    }
    let size = meta.len();
    if size == 0 {
        return Err(AppsError::InvalidInput("APK file is empty.".to_string()));
    }
    if size > MAX_APK_FILE_SIZE_BYTES {
        return Err(AppsError::InvalidInput(
            "APK file exceeds the 2 GiB safety limit.".to_string(),
        ));
    }

    let file_name = canonical
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("app.apk")
        .to_string();

    Ok((canonical, file_name, size))
}

/// Inspects an APK's ZIP central directory without extracting any files to disk (zero zip-slip risk)
/// and returns all detected native library ABIs under `lib/<abi>/*.so`.
pub fn inspect_apk_abis_from_file(path: &Path) -> Result<Vec<String>, AppsError> {
    let file = File::open(path)
        .map_err(|e| AppsError::Storage(format!("Failed to open APK {}: {e}", path.display())))?;
    let archive = ZipArchive::new(file).map_err(|e| {
        AppsError::InvalidInput(format!("File is not a valid APK/ZIP archive: {e}"))
    })?;

    let entry_count = archive.len();
    if entry_count > MAX_ZIP_ENTRIES {
        return Err(AppsError::InvalidInput(format!(
            "APK contains too many ZIP entries ({entry_count} > {MAX_ZIP_ENTRIES})."
        )));
    }

    let mut abis = BTreeSet::new();
    for idx in 0..entry_count {
        let Some(name) = archive.name_for_index(idx) else {
            continue;
        };
        let normalized = name.replace('\\', "/");
        let Some(rest) = normalized.strip_prefix("lib/") else {
            continue;
        };
        let Some((abi, file_part)) = rest.split_once('/') else {
            continue;
        };
        if !file_part.is_empty()
            && file_part.to_ascii_lowercase().ends_with(".so")
            && KNOWN_ANDROID_ABIS.contains(&abi)
        {
            abis.insert(abi.to_string());
        }
    }

    Ok(abis.into_iter().collect())
}

/// Evaluates whether an APK's native ABIs are compatible with a TV's `supported_abis`.
pub fn check_abi_compatibility(
    detected_abis: &[String],
    supported_abis: &[String],
) -> (bool, String) {
    if detected_abis.is_empty() {
        return (
            true,
            "Universal APK (no native libraries) — compatible with all TV CPUs.".to_string(),
        );
    }

    if supported_abis.is_empty() {
        return (
            true,
            format!(
                "Contains native libraries ({}); device ABI unavailable, proceeding with caution.",
                detected_abis.join(", ")
            ),
        );
    }

    if let Some(matched) = supported_abis
        .iter()
        .find(|dev_abi| detected_abis.iter().any(|apk_abi| apk_abi == *dev_abi))
    {
        return (true, format!("Compatible — matched TV ABI {matched}."));
    }

    (
        false,
        format!(
            "Incompatible APK: built for [{}], but this TV supports [{}].",
            detected_abis.join(", "),
            supported_abis.join(", ")
        ),
    )
}

/// Performs pure local preflight inspection on an `.apk` file before installing.
pub fn inspect_local_apk(
    file_path: &Path,
    supported_abis: &[String],
    low_space_warning: bool,
) -> Result<ApkPreflightInfo, AppsError> {
    let (canonical, file_name, file_size_bytes) = validate_local_apk_path(file_path)?;
    let detected_abis = inspect_apk_abis_from_file(&canonical)?;
    let (compatible, compatibility_note) = check_abi_compatibility(&detected_abis, supported_abis);

    Ok(ApkPreflightInfo {
        file_name,
        file_size_bytes,
        detected_abis,
        compatible,
        compatibility_note,
        will_trim_caches: low_space_warning,
    })
}

/// Extracts a concise human-readable error message from `adb install` output.
pub fn parse_adb_install_failure(stdout: &str, stderr: &str) -> String {
    let combined = format!("{stdout}\n{stderr}");
    for line in combined.lines() {
        let trimmed = line.trim();
        if trimmed.contains("INSTALL_FAILED_") || trimmed.starts_with("Failure [") {
            return trimmed.to_string();
        }
    }
    let fallback = combined.trim();
    if fallback.is_empty() {
        "APK installation failed with an unknown ADB error.".to_string()
    } else {
        fallback.to_string()
    }
}

fn emit_progress(
    cb: &Option<InstallProgressCallback>,
    job_id: &str,
    phase: InstallPhase,
    progress_percent: Option<f32>,
    message: impl Into<String>,
) {
    if let Some(callback) = cb {
        callback(InstallProgressEvent {
            job_id: job_id.to_string(),
            phase,
            progress_percent,
            message: message.into(),
        });
    }
}

/// Validates, optionally trims caches when low on space, and sideloads a local APK over ADB.
#[allow(clippy::too_many_arguments)]
pub async fn install_local_apk(
    runner: &AdbRunner,
    serial: &str,
    file_path: &Path,
    allow_downgrade: bool,
    supported_abis: &[String],
    low_space_warning: bool,
    job_id: Option<String>,
    on_progress: Option<InstallProgressCallback>,
) -> Result<ApkInstallResult, AppsError> {
    let clean_serial = validate_serial(serial)?;
    let job_id = job_id.unwrap_or_else(|| Uuid::new_v4().to_string());

    emit_progress(
        &on_progress,
        &job_id,
        InstallPhase::Verifying,
        Some(15.0),
        "Inspecting APK compatibility...",
    );

    let (canonical, _, _) = validate_local_apk_path(file_path).inspect_err(|e| {
        emit_progress(
            &on_progress,
            &job_id,
            InstallPhase::Error,
            None,
            e.to_string(),
        );
    })?;
    let preflight =
        inspect_local_apk(&canonical, supported_abis, low_space_warning).inspect_err(|e| {
            emit_progress(
                &on_progress,
                &job_id,
                InstallPhase::Error,
                None,
                e.to_string(),
            );
        })?;

    if !preflight.compatible {
        let msg = preflight.compatibility_note.clone();
        emit_progress(&on_progress, &job_id, InstallPhase::Error, None, &msg);
        return Err(AppsError::IncompatibleAbi(msg));
    }

    let mut trimmed_caches = false;
    if low_space_warning {
        emit_progress(
            &on_progress,
            &job_id,
            InstallPhase::Verifying,
            Some(30.0),
            "Low TV storage detected — clearing app caches before install...",
        );
        if let Ok(out) = runner
            .shell_allow_nonzero(&clean_serial, &["pm", "trim-caches", "999G"], TRIM_TIMEOUT)
            .await
        {
            trimmed_caches = out.exit_code == 0;
        }
    }

    emit_progress(
        &on_progress,
        &job_id,
        InstallPhase::Installing,
        Some(65.0),
        format!("Installing {} on TV...", preflight.file_name),
    );

    let path_str = canonical
        .to_str()
        .ok_or_else(|| AppsError::InvalidInput("APK path contains non-UTF-8 characters.".into()))?;

    let mut args = vec!["-s", clean_serial.as_str(), "install", "-r"];
    if allow_downgrade {
        args.push("-d");
    }
    args.push(path_str);

    let output = runner
        .run_allow_nonzero(&args, INSTALL_TIMEOUT)
        .await
        .inspect_err(|e| {
            emit_progress(
                &on_progress,
                &job_id,
                InstallPhase::Error,
                None,
                e.to_string(),
            );
        })?;

    let stdout_lower = output.stdout.to_ascii_lowercase();
    if output.exit_code != 0 || !stdout_lower.contains("success") {
        let reason = parse_adb_install_failure(&output.stdout, &output.stderr);
        emit_progress(&on_progress, &job_id, InstallPhase::Error, None, &reason);
        return Err(AppsError::InstallFailed(reason));
    }

    let message = if trimmed_caches {
        format!(
            "Installed {} successfully (app caches cleared first).",
            preflight.file_name
        )
    } else {
        format!("Installed {} successfully.", preflight.file_name)
    };

    emit_progress(
        &on_progress,
        &job_id,
        InstallPhase::Done,
        Some(100.0),
        &message,
    );

    Ok(ApkInstallResult {
        installed: true,
        package_name: None,
        trimmed_caches,
        preflight,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn make_fake_apk(entries: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tv_studio_apk_test_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.apk");
        let file = File::create(&path).unwrap();
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default();
        for name in entries {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(b"stub").unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn detects_abis_without_extracting_zip_entries() {
        let apk = make_fake_apk(&[
            "AndroidManifest.xml",
            "classes.dex",
            "lib/arm64-v8a/libapp.so",
            "lib/armeabi-v7a/libapp.so",
            "lib/arm64-v8a/README.txt",
            "../../evil/traversal.so", // ignored; never extracted!
        ]);
        let abis = inspect_apk_abis_from_file(&apk).unwrap();
        assert_eq!(abis, vec!["arm64-v8a", "armeabi-v7a"]);
        let _ = fs::remove_dir_all(apk.parent().unwrap());
    }

    #[test]
    fn checks_abi_compatibility_matrix() {
        // Universal pure Java/Kotlin APK
        let (ok, _) = check_abi_compatibility(&[], &["armeabi-v7a".into()]);
        assert!(ok);

        // Exact match
        let (ok, msg) = check_abi_compatibility(&["armeabi-v7a".into()], &["armeabi-v7a".into()]);
        assert!(ok);
        assert!(msg.contains("armeabi-v7a"));

        // Multi-ABI APK on 32-bit TV
        let (ok, msg) = check_abi_compatibility(
            &["arm64-v8a".into(), "armeabi-v7a".into()],
            &["armeabi-v7a".into()],
        );
        assert!(ok);
        assert!(msg.contains("armeabi-v7a"));

        // Incompatible arm64-only APK on 32-bit TV
        let (ok, msg) = check_abi_compatibility(&["arm64-v8a".into()], &["armeabi-v7a".into()]);
        assert!(!ok);
        assert!(msg.contains("Incompatible"));
    }

    #[test]
    fn rejects_non_apk_extension() {
        let res = validate_local_apk_path(Path::new("/tmp/not-an-app.zip"));
        assert!(res.is_err());
    }

    #[test]
    fn parses_adb_install_failures() {
        let out = "Performing Streamed Install\nadb: failed to install foo.apk: Failure [INSTALL_FAILED_NO_MATCHING_ABIS: Failed to extract native libraries]";
        let msg = parse_adb_install_failure(out, "");
        assert!(msg.contains("INSTALL_FAILED_NO_MATCHING_ABIS"));
    }
}
