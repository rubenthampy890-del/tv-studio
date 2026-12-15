use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::net::TcpStream;

use super::runner::{AdbError, AdbRunner};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdbSource {
    Bundled,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbBinaryInfo {
    pub path: String,
    pub source: AdbSource,
    pub version: String,
    pub server_running: bool,
}

#[derive(Debug, Clone)]
pub struct ResolvedAdb {
    pub path: PathBuf,
    pub source: AdbSource,
}

/// Returns the platform-specific executable file name for `adb`.
fn adb_filename() -> &'static str {
    if cfg!(windows) {
        "adb.exe"
    } else {
        "adb"
    }
}

/// Returns the current compile-time target triple for Tauri sidecar fallback lookups.
fn current_target_triple() -> &'static str {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "aarch64-apple-darwin"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "x86_64-apple-darwin"
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "x86_64-pc-windows-msvc"
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        "aarch64-pc-windows-msvc"
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "x86_64-unknown-linux-gnu"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "aarch64-unknown-linux-gnu"
    }
    #[cfg(not(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
    )))]
    {
        "unknown"
    }
}

/// Returns the Tauri target-triple suffixed sidecar file name (e.g. `adb-aarch64-apple-darwin`).
fn adb_sidecar_filename() -> String {
    if cfg!(windows) {
        format!("adb-{}.exe", current_target_triple())
    } else {
        format!("adb-{}", current_target_triple())
    }
}

/// Builds the ordered list of candidate bundled `adb` paths to inspect before falling back to `PATH`.
pub fn candidate_bundled_paths(
    exe_dir: Option<&Path>,
    resource_dir: Option<&Path>,
) -> Vec<PathBuf> {
    let plain = adb_filename();
    let triple = adb_sidecar_filename();
    let mut candidates = Vec::new();

    if let Some(dir) = exe_dir {
        candidates.push(dir.join(plain));
        candidates.push(dir.join(&triple));
        candidates.push(dir.join("binaries").join(plain));
        candidates.push(dir.join("binaries").join(&triple));

        // macOS .app bundle layout: Contents/MacOS/<exe> -> Contents/Resources/...
        if let Some(contents_dir) = dir.parent() {
            let resources = contents_dir.join("Resources");
            candidates.push(resources.join(plain));
            candidates.push(resources.join(&triple));
            candidates.push(resources.join("binaries").join(plain));
            candidates.push(resources.join("binaries").join(&triple));
        }
    }

    if let Some(dir) = resource_dir {
        candidates.push(dir.join(plain));
        candidates.push(dir.join(&triple));
        candidates.push(dir.join("binaries").join(plain));
        candidates.push(dir.join("binaries").join(&triple));
    }

    candidates
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Searches the `PATH` environment variable (absolute entries only) and standard Linux SDK paths
/// for a system `adb` binary without invoking a subprocess.
fn find_system_adb_in_path() -> Option<PathBuf> {
    let exe_name = adb_filename();

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            if !dir.is_absolute() {
                continue;
            }
            let candidate = dir.join(exe_name);
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        let mut standard_paths = vec![
            PathBuf::from("/usr/bin/adb"),
            PathBuf::from("/usr/lib/android-sdk/platform-tools/adb"),
        ];
        if let Some(home) = std::env::var_os("HOME") {
            standard_paths.push(
                PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("android-sdk")
                    .join("platform-tools")
                    .join("adb"),
            );
        }
        for candidate in standard_paths {
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }

    None
}

/// Resolves the `adb` binary, preferring bundled Tauri sidecars over the system `PATH` fallback.
pub fn resolve_adb(resource_dir: Option<&Path>) -> Result<ResolvedAdb, AdbError> {
    let exe_path = std::env::current_exe().ok();
    let exe_dir = exe_path.as_deref().and_then(Path::parent);

    for candidate in candidate_bundled_paths(exe_dir, resource_dir) {
        if is_executable_file(&candidate) {
            return Ok(ResolvedAdb {
                path: candidate,
                source: AdbSource::Bundled,
            });
        }
    }

    if let Some(system_path) = find_system_adb_in_path() {
        return Ok(ResolvedAdb {
            path: system_path,
            source: AdbSource::System,
        });
    }

    Err(AdbError::NotFound(
        "ADB binary not found. TV Studio checked bundled sidecars and your system PATH. \
         Reinstall TV Studio or install Android SDK Platform-Tools and ensure `adb` is in PATH."
            .to_string(),
    ))
}

/// Parses a concise version string from `adb version` output.
pub fn parse_adb_version(stdout: &str) -> String {
    let mut primary: Option<&str> = None;
    let mut build: Option<&str> = None;

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if primary.is_none() && line.starts_with("Android Debug Bridge version") {
            primary = Some(
                line.trim_start_matches("Android Debug Bridge version")
                    .trim(),
            );
        } else if build.is_none() && line.starts_with("Version ") {
            build = Some(line.trim_start_matches("Version ").trim());
        }
    }

    match (primary, build) {
        (Some(p), Some(b)) if !p.is_empty() && !b.is_empty() => format!("{p} ({b})"),
        (Some(p), _) if !p.is_empty() => p.to_string(),
        (_, Some(b)) if !b.is_empty() => b.to_string(),
        _ => stdout
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("unknown")
            .to_string(),
    }
}

/// Checks whether the local ADB server daemon is listening on `127.0.0.1:5037` without starting it.
pub async fn is_adb_server_running() -> bool {
    let addr = "127.0.0.1:5037";
    tokio::time::timeout(Duration::from_millis(150), TcpStream::connect(addr))
        .await
        .map(|res| res.is_ok())
        .unwrap_or(false)
}

/// Resolves `adb`, reads its version, and checks whether the local ADB server daemon is running.
pub async fn probe_adb_info(resource_dir: Option<&Path>) -> Result<AdbBinaryInfo, AdbError> {
    let resolved = resolve_adb(resource_dir)?;
    let runner = AdbRunner::new(resolved.clone());
    let output = runner
        .run_with_timeout(&["version"], Duration::from_secs(5))
        .await?;
    let version = parse_adb_version(&output.stdout);
    let server_running = is_adb_server_running().await;

    Ok(AdbBinaryInfo {
        path: resolved.path.to_string_lossy().into_owned(),
        source: resolved.source,
        version,
        server_running,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_adb_version_output() {
        let sample = "\
Android Debug Bridge version 1.0.41
Version 37.0.1-15733141
Installed as /opt/homebrew/bin/adb
Running on Darwin 27.2.0 (arm64)
";
        assert_eq!(parse_adb_version(sample), "1.0.41 (37.0.1-15733141)");
    }

    #[test]
    fn parses_short_adb_version_output() {
        assert_eq!(
            parse_adb_version("Android Debug Bridge version 1.0.40\n"),
            "1.0.40"
        );
    }

    #[test]
    fn handles_unexpected_adb_version_output() {
        assert_eq!(
            parse_adb_version("\n  custom-adb 9.9  \n"),
            "custom-adb 9.9"
        );
        assert_eq!(parse_adb_version(""), "unknown");
    }

    #[test]
    fn candidate_bundled_paths_include_exe_resources_and_triple() {
        let exe_dir = Path::new("/Applications/TV Studio.app/Contents/MacOS");
        let res_dir = Path::new("/Applications/TV Studio.app/Contents/Resources");
        let paths = candidate_bundled_paths(Some(exe_dir), Some(res_dir));

        let plain = adb_filename();
        let triple = adb_sidecar_filename();

        assert!(paths.contains(&exe_dir.join(plain)));
        assert!(paths.contains(&exe_dir.join(&triple)));
        assert!(paths.contains(&res_dir.join(plain)));
        assert!(paths.contains(&res_dir.join("binaries").join(plain)));
        assert!(paths.contains(&res_dir.join("binaries").join(&triple)));
    }
}
