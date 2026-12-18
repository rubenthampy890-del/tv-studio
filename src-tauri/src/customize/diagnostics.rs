use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adb::{ActiveConnection, AdbBinaryInfo, AdbRunner};
use crate::telemetry::collect_telemetry;

use super::CustomizeError;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportDiagnosticResult {
    pub saved_path: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RedactedAdbInfo {
    source: String,
    version: String,
    server_running: bool,
    path_redacted: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RedactedConnection {
    serial_redacted: String,
    host_redacted: Option<String>,
    port: Option<u16>,
    mode: String,
    state: String,
    model: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticReport {
    schema_version: u32,
    generated_at_iso: String,
    app_version: String,
    os: String,
    arch: String,
    privacy_note: String,
    adb: Option<RedactedAdbInfo>,
    active_connection: Option<RedactedConnection>,
    telemetry: Option<serde_json::Value>,
    telemetry_note: Option<String>,
}

/// Redacts IPv4 last two octets (`192.168.1.50` -> `192.168.x.x`) and IPv6 host portions.
pub fn redact_ip(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('[').trim_end_matches(']');
    let octets: Vec<&str> = trimmed.split('.').collect();
    if octets.len() == 4 && octets.iter().all(|o| o.parse::<u8>().is_ok()) {
        return format!("{}.{}.x.x", octets[0], octets[1]);
    }
    if trimmed.contains(':') {
        let groups: Vec<&str> = trimmed.split(':').collect();
        if groups.len() >= 2 {
            return format!("{}:{}:xxxx:xxxx", groups[0], groups[1]);
        }
    }
    "<redacted-host>".to_string()
}

/// Redacts an ADB device serial so LAN IPs, ports, and USB identifiers are never exported raw.
pub fn redact_serial(serial: &str) -> String {
    let trimmed = serial.trim();
    if let Some((host, _port)) = trimmed.rsplit_once(':') {
        if !host.contains(':') || host.starts_with('[') {
            return format!("{}:<redacted>", redact_ip(host));
        }
    }
    if trimmed.contains("_adb-tls-") {
        return "adb-tls-<redacted>".to_string();
    }
    "<redacted-serial>".to_string()
}

/// Scrubs home-directory usernames (case-insensitive on Windows), embedded IPv4 addresses,
/// and optional trailing `:port` suffixes from arbitrary strings/paths.
pub fn redact_text(input: &str) -> String {
    let mut out = input.to_string();

    for (prefix, case_insensitive) in [("/Users/", false), ("/home/", false), ("c:\\users\\", true)]
    {
        let mut cursor = 0usize;
        while cursor < out.len() {
            let haystack = if case_insensitive {
                out[cursor..].to_ascii_lowercase()
            } else {
                out[cursor..].to_string()
            };
            let Some(rel_start) = haystack.find(prefix) else {
                break;
            };
            let after_prefix = cursor + rel_start + prefix.len();
            let rest = &out[after_prefix..];
            let sep_len = rest.find(['/', '\\', ' ', '"', '\'']).unwrap_or(rest.len());
            if sep_len == 0 {
                cursor = after_prefix;
                continue;
            }
            if &out[after_prefix..after_prefix + sep_len] != "<user>" {
                out.replace_range(after_prefix..after_prefix + sep_len, "<user>");
            }
            cursor = after_prefix + "<user>".len();
        }
    }

    // Scrub inline IPv4 tokens and optional trailing `:port`.
    let mut result = String::with_capacity(out.len());
    let mut skip_port = false;

    for chunk in out.split_inclusive(|c: char| !c.is_ascii_digit() && c != '.') {
        if skip_port {
            skip_port = false;
            let digits_end = chunk
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(chunk.len());
            if digits_end > 0 && digits_end <= 5 {
                if let Ok(port) = chunk[..digits_end].parse::<u32>() {
                    if (1..=65535).contains(&port) {
                        result.push_str("<redacted>");
                        result.push_str(&chunk[digits_end..]);
                        continue;
                    }
                }
            }
        }

        let trimmed_end = chunk.trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.');
        let suffix = &chunk[trimmed_end.len()..];
        let octets: Vec<&str> = trimmed_end.split('.').collect();
        if octets.len() == 4 && octets.iter().all(|o| o.parse::<u8>().is_ok()) {
            result.push_str(&format!("{}.{}.x.x", octets[0], octets[1]));
            result.push_str(suffix);
            if suffix == ":" {
                skip_port = true;
            }
        } else {
            result.push_str(chunk);
        }
    }
    result
}

/// Validates the destination path for a diagnostic report export (`.json`, non-symlink).
pub fn validate_output_json_path(output_path: &Path) -> Result<(), CustomizeError> {
    let ext = output_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "json" {
        return Err(CustomizeError::InvalidInput(
            "Diagnostic report output path must end with .json.".to_string(),
        ));
    }
    if let Ok(meta) = fs::symlink_metadata(output_path) {
        if meta.file_type().is_symlink() {
            return Err(CustomizeError::InvalidInput(
                "Refusing to overwrite a symlink file.".to_string(),
            ));
        }
    }
    Ok(())
}

fn rename_with_retry(from: &Path, to: &Path) -> Result<(), std::io::Error> {
    #[cfg(windows)]
    {
        for attempt in 0..5 {
            match fs::rename(from, to) {
                Ok(()) => return Ok(()),
                Err(err) if attempt < 4 && err.kind() == std::io::ErrorKind::PermissionDenied => {
                    std::thread::sleep(std::time::Duration::from_millis(25 * (attempt + 1)));
                }
                Err(err) => return Err(err),
            }
        }
    }
    fs::rename(from, to)
}

/// Exports a redacted, shareable JSON diagnostic report atomically.
pub async fn export_diagnostic_report(
    runner: Option<&AdbRunner>,
    serial: Option<&str>,
    adb_info: Option<&AdbBinaryInfo>,
    active_conn: Option<&ActiveConnection>,
    output_path: &Path,
) -> Result<ExportDiagnosticResult, CustomizeError> {
    validate_output_json_path(output_path)?;

    let parent = output_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|e| CustomizeError::Storage(format!("Failed to create output directory: {e}")))?;

    let (telemetry, telemetry_note) = match (runner, serial) {
        (Some(r), Some(s)) => match collect_telemetry(r, s).await {
            Ok(mut t) => {
                t.serial = redact_serial(&t.serial);
                (serde_json::to_value(t).ok(), None)
            }
            Err(err) => (
                None,
                Some(redact_text(&format!("Telemetry unavailable: {err}"))),
            ),
        },
        _ => (None, Some("No active TV connected.".to_string())),
    };

    let redacted_adb = adb_info.map(|info| RedactedAdbInfo {
        source: format!("{:?}", info.source).to_ascii_lowercase(),
        version: redact_text(&info.version),
        server_running: info.server_running,
        path_redacted: redact_text(&info.path),
    });

    let redacted_conn = active_conn.map(|c| RedactedConnection {
        serial_redacted: redact_serial(&c.serial),
        host_redacted: c.host.as_deref().map(redact_ip),
        port: None,
        mode: format!("{:?}", c.mode).to_ascii_lowercase(),
        state: format!("{:?}", c.state).to_ascii_lowercase(),
        model: c.model.clone(),
    });

    let report = DiagnosticReport {
        schema_version: 1,
        generated_at_iso: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        privacy_note:
            "Local IP octets, ports, device serials, usernames, and pairing codes are redacted."
                .to_string(),
        adb: redacted_adb,
        active_connection: redacted_conn,
        telemetry,
        telemetry_note,
    };

    let bytes = serde_json::to_vec_pretty(&report)
        .map_err(|e| CustomizeError::Storage(format!("Failed to serialize report: {e}")))?;

    let tmp_path = parent.join(format!(".tmp-diag-{}.json", Uuid::new_v4()));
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
        rename_with_retry(&tmp_path, output_path)?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(CustomizeError::Storage(format!(
            "Failed to write diagnostic report: {err}"
        )));
    }

    Ok(ExportDiagnosticResult {
        saved_path: output_path.to_string_lossy().into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_ips_serials_and_home_usernames() {
        assert_eq!(redact_ip("192.168.1.50"), "192.168.x.x");
        assert_eq!(redact_ip("10.0.42.9"), "10.0.x.x");
        assert_eq!(redact_ip("[fe80::1:2:3]"), "fe80::xxxx:xxxx");

        assert_eq!(redact_serial("192.168.1.50:5555"), "192.168.x.x:<redacted>");
        assert_eq!(
            redact_serial("adb-XYZ123._adb-tls-connect._tcp"),
            "adb-tls-<redacted>"
        );
        assert_eq!(redact_serial("R58N123456"), "<redacted-serial>");

        assert_eq!(
            redact_text("/Users/alice/bin/adb failed connecting to 192.168.1.50:5555"),
            "/Users/<user>/bin/adb failed connecting to 192.168.x.x:<redacted>"
        );
        assert_eq!(
            redact_text("/Users/alice/a /Users/bob/b C:\\USERS\\carol\\AppData"),
            "/Users/<user>/a /Users/<user>/b C:\\USERS\\<user>\\AppData"
        );
        assert_eq!(
            redact_text("/home/bob/.local/share/tvstudio"),
            "/home/<user>/.local/share/tvstudio"
        );
    }

    #[test]
    fn validates_json_output_extension() {
        assert!(validate_output_json_path(Path::new("/tmp/report.json")).is_ok());
        assert!(validate_output_json_path(Path::new("/tmp/report.JSON")).is_ok());
        assert!(validate_output_json_path(Path::new("/tmp/report.txt")).is_err());
        assert!(validate_output_json_path(Path::new("/tmp/report")).is_err());
    }
}
