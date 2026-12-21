use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use url::Url;
use uuid::Uuid;

use crate::adb::AdbRunner;

use super::apk::{install_local_apk, ApkInstallResult};
use super::{AppsError, InstallPhase, InstallProgressCallback, InstallProgressEvent};

pub const ALLOWED_DOWNLOAD_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
pub const MAX_APK_DOWNLOAD_BYTES: u64 = 500 * 1024 * 1024; // 500 MiB
const API_TIMEOUT: Duration = Duration::from_secs(10);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(180);
const HUB_CHECK_CONCURRENCY: usize = 4;
const USER_AGENT: &str = concat!("TV-Studio/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetMatching {
    #[serde(default)]
    pub preferred_patterns: Vec<String>,
    #[serde(default)]
    pub exclude_patterns: Vec<String>,
    #[serde(default)]
    pub abi_patterns: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppHubEntry {
    pub id: String,
    pub name: String,
    pub package_id: String,
    pub category: String,
    pub summary: String,
    pub description: String,
    pub license: String,
    pub github_repo: Option<String>,
    pub upstream_repo_url: Option<String>,
    pub homepage: String,
    pub official_download_url: String,
    #[serde(default)]
    pub has_github_release_apks: bool,
    pub release_channel: Option<String>,
    pub asset_matching: Option<AssetMatching>,
    pub sha256_source: Option<String>,
    pub min_android_sdk: Option<u32>,
    #[serde(default)]
    pub tv_leanback_native: bool,
    #[serde(default)]
    pub needs_verification: bool,
    pub verify_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppHubCatalog {
    pub schema_version: u32,
    pub updated_at: String,
    pub notes: Option<String>,
    pub apps: Vec<AppHubEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppHubAssetInfo {
    pub name: String,
    pub download_url: String,
    pub size_bytes: u64,
    pub matched_abi: Option<String>,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppHubReleaseInfo {
    pub app_id: String,
    pub available: bool,
    pub tag_name: Option<String>,
    pub release_url: Option<String>,
    pub published_at: Option<String>,
    pub matched_asset: Option<AppHubAssetInfo>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

/// Resolves the bundled `resources/catalogs/apps.json` path across env, bundle, and dev layouts.
pub fn locate_apps_catalog(resource_dir: Option<&Path>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(env_path) = std::env::var("TVSTUDIO_APPS_CATALOG") {
        let p = PathBuf::from(env_path);
        if !p.as_os_str().is_empty() {
            candidates.push(p);
        }
    }
    if let Some(dir) = resource_dir {
        candidates.push(dir.join("resources").join("catalogs").join("apps.json"));
        candidates.push(dir.join("catalogs").join("apps.json"));
        candidates.push(dir.join("apps.json"));
    }
    #[cfg(debug_assertions)]
    {
        candidates.push(PathBuf::from("resources/catalogs/apps.json"));
        candidates.push(PathBuf::from("../resources/catalogs/apps.json"));
    }

    candidates.into_iter().find(|p| p.is_file())
}

/// Loads and parses the bundled App Hub catalog JSON.
pub fn fetch_app_hub_catalog(resource_dir: Option<&Path>) -> Result<AppHubCatalog, AppsError> {
    let path = locate_apps_catalog(resource_dir).ok_or_else(|| {
        AppsError::Catalog(
            "Bundled App Hub catalog (resources/catalogs/apps.json) not found.".into(),
        )
    })?;
    let raw = fs::read_to_string(&path).map_err(|e| {
        AppsError::Catalog(format!(
            "Failed to read App Hub catalog {}: {e}",
            path.display()
        ))
    })?;
    serde_json::from_str(&raw).map_err(|e| {
        AppsError::Catalog(format!(
            "Failed to parse App Hub catalog {}: {e}",
            path.display()
        ))
    })
}

/// Validates a GitHub `owner/repo` slug against path injection.
pub fn validate_github_repo_slug(slug: &str) -> Result<(String, String), AppsError> {
    let trimmed = slug.trim();
    let Some((owner, repo)) = trimmed.split_once('/') else {
        return Err(AppsError::InvalidInput(format!(
            "Invalid GitHub repository slug '{trimmed}'."
        )));
    };
    if repo.contains('/') {
        return Err(AppsError::InvalidInput(format!(
            "Invalid GitHub repository slug '{trimmed}'."
        )));
    }
    let valid_part = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.len() <= 100
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    if !valid_part(owner) || !valid_part(repo) {
        return Err(AppsError::InvalidInput(format!(
            "Invalid GitHub repository slug '{trimmed}'."
        )));
    }
    Ok((owner.to_string(), repo.to_string()))
}

/// Enforces HTTPS-only, default port, no userinfo, and exact host allowlist for APK downloads.
pub fn validate_download_url(raw: &str) -> Result<Url, AppsError> {
    let url = Url::parse(raw.trim())
        .map_err(|e| AppsError::InvalidInput(format!("Invalid download URL: {e}")))?;

    if url.scheme() != "https" {
        return Err(AppsError::InvalidInput(
            "APK downloads must use HTTPS.".to_string(),
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AppsError::InvalidInput(
            "Download URL must not contain embedded credentials.".to_string(),
        ));
    }
    if let Some(port) = url.port() {
        if port != 443 {
            return Err(AppsError::InvalidInput(format!(
                "Download URL uses disallowed port {port}."
            )));
        }
    }
    let host = url
        .host_str()
        .ok_or_else(|| AppsError::InvalidInput("Download URL is missing a host.".to_string()))?
        .to_ascii_lowercase();

    if !ALLOWED_DOWNLOAD_HOSTS.contains(&host.as_str()) {
        return Err(AppsError::InvalidInput(format!(
            "Download host '{host}' is not on the TV Studio allowlist."
        )));
    }

    Ok(url)
}

/// Parses a GitHub release asset `digest` string (e.g. `"sha256:abc123..."`).
fn extract_sha256_digest(digest: Option<&str>) -> Option<String> {
    let raw = digest?.trim();
    let hex_part = raw
        .strip_prefix("sha256:")
        .or_else(|| raw.strip_prefix("SHA256:"))?;
    let clean = hex_part.trim().to_ascii_lowercase();
    if clean.len() == 64 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(clean)
    } else {
        None
    }
}

/// Validates that `actual_hex` matches `expected_raw` (case-insensitive, optional `sha256:` prefix).
pub fn verify_sha256_hex(actual_hex: &str, expected_raw: &str) -> Result<(), AppsError> {
    let expected = expected_raw
        .trim()
        .strip_prefix("sha256:")
        .or_else(|| expected_raw.trim().strip_prefix("SHA256:"))
        .unwrap_or(expected_raw.trim())
        .to_ascii_lowercase();

    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AppsError::InvalidInput(
            "Expected SHA-256 checksum must be a valid 64-character hex string.".to_string(),
        ));
    }

    // Constant-time-style byte diff accumulation.
    let actual_bytes = actual_hex.as_bytes();
    let expected_bytes = expected.as_bytes();
    if actual_bytes.len() != expected_bytes.len() {
        return Err(AppsError::IntegrityCheckFailed(
            "Downloaded APK failed SHA-256 integrity verification.".to_string(),
        ));
    }
    let mut diff = 0u8;
    for (a, b) in actual_bytes.iter().zip(expected_bytes.iter()) {
        diff |= a ^ b;
    }
    if diff != 0 {
        return Err(AppsError::IntegrityCheckFailed(format!(
            "SHA-256 mismatch! Expected {expected}, got {actual_hex}. File was deleted for safety."
        )));
    }
    Ok(())
}

/// ReDoS-free regex-subset matcher supporting `^`, `$`, `.*`, backslash escapes (`\.`), and literals.
fn pattern_matches(pattern: &str, text: &str) -> bool {
    let lower_text = text.to_ascii_lowercase();
    let mut pat = pattern;
    let anchored_start = if let Some(rest) = pat.strip_prefix('^') {
        pat = rest;
        true
    } else {
        false
    };
    let anchored_end = if let Some(rest) = pat.strip_suffix('$') {
        pat = rest;
        true
    } else {
        false
    };

    // Split on `.*` into literal tokens.
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut chars = pat.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '.' && chars.peek() == Some(&'*') {
            chars.next();
            tokens.push(std::mem::take(&mut current));
        } else if ch == '\\' {
            if let Some(esc) = chars.next() {
                current.push(esc.to_ascii_lowercase());
            }
        } else {
            current.push(ch.to_ascii_lowercase());
        }
    }
    tokens.push(current);

    let mut pos = 0usize;
    for (idx, tok) in tokens.iter().enumerate() {
        if idx == 0 && idx == tokens.len() - 1 && anchored_start && anchored_end {
            return lower_text == *tok;
        }
        if idx == 0 && anchored_start {
            if !lower_text.starts_with(tok.as_str()) {
                return false;
            }
            pos = tok.len();
            continue;
        }
        if idx == tokens.len() - 1 && anchored_end {
            return lower_text[pos..].ends_with(tok.as_str());
        }
        if tok.is_empty() {
            continue;
        }
        match lower_text[pos..].find(tok.as_str()) {
            Some(rel) => pos += rel + tok.len(),
            None => return false,
        }
    }

    true
}

/// Selects the best matching APK asset from a GitHub release using `assetMatching` and device ABIs.
pub fn match_release_asset(
    entry: &AppHubEntry,
    assets: &[AppHubAssetInfo],
    supported_abis: &[String],
) -> Option<AppHubAssetInfo> {
    let apk_assets: Vec<&AppHubAssetInfo> = assets
        .iter()
        .filter(|a| a.name.to_ascii_lowercase().ends_with(".apk"))
        .collect();
    if apk_assets.is_empty() {
        return None;
    }

    let matching = entry.asset_matching.as_ref();

    let filtered: Vec<&AppHubAssetInfo> = apk_assets
        .into_iter()
        .filter(|a| {
            let Some(m) = matching else {
                return true;
            };
            if m.exclude_patterns
                .iter()
                .any(|p| pattern_matches(p, &a.name))
            {
                return false;
            }
            if m.preferred_patterns.is_empty() {
                return true;
            }
            m.preferred_patterns
                .iter()
                .any(|p| pattern_matches(p, &a.name))
        })
        .collect();

    if filtered.is_empty() {
        return None;
    }

    if let Some(m) = matching {
        // 1. Prefer exact ABI match in the TV's preferred ABI order.
        for abi in supported_abis {
            if let Some(pat) = m.abi_patterns.get(abi) {
                if let Some(hit) = filtered.iter().find(|a| pattern_matches(pat, &a.name)) {
                    let mut chosen = (*hit).clone();
                    chosen.matched_abi = Some(abi.clone());
                    return Some(chosen);
                }
            }
        }
        // 2. Fallback to `universal` pattern.
        if let Some(pat) = m.abi_patterns.get("universal") {
            if let Some(hit) = filtered.iter().find(|a| pattern_matches(pat, &a.name)) {
                let mut chosen = (*hit).clone();
                chosen.matched_abi = Some("universal".to_string());
                return Some(chosen);
            }
        }
    }

    // An explicit ABI map rules out all remaining assets.
    if matching.is_some_and(|m| !m.abi_patterns.is_empty()) {
        return None;
    }
    Some(filtered[0].clone())
}

fn shared_api_client() -> Result<&'static Client, AppsError> {
    static CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();
    let res = CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent(USER_AGENT)
            .timeout(API_TIMEOUT)
            .pool_idle_timeout(Duration::from_secs(60))
            .pool_max_idle_per_host(4)
            .redirect(Policy::limited(3))
            .build()
            .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
    });
    res.as_ref().map_err(|e| AppsError::Network(e.clone()))
}

fn shared_download_client() -> Result<&'static Client, AppsError> {
    static CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();
    let res = CLIENT.get_or_init(|| {
        let redirect_policy = Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.error("Too many redirects while downloading APK.");
            }
            let next_url = attempt.url().as_str();
            if let Err(err) = validate_download_url(next_url) {
                return attempt.error(err.to_string());
            }
            attempt.follow()
        });

        Client::builder()
            .user_agent(USER_AGENT)
            .timeout(DOWNLOAD_TIMEOUT)
            .pool_idle_timeout(Duration::from_secs(60))
            .redirect(redirect_policy)
            .build()
            .map_err(|e| format!("Failed to initialize download client: {e}"))
    });
    res.as_ref().map_err(|e| AppsError::Network(e.clone()))
}

async fn check_single_entry(
    client: Client,
    entry: AppHubEntry,
    supported_abis: Arc<Vec<String>>,
) -> AppHubReleaseInfo {
    if !entry.has_github_release_apks || entry.needs_verification {
        return AppHubReleaseInfo {
            app_id: entry.id,
            available: false,
            tag_name: None,
            release_url: Some(entry.official_download_url),
            published_at: None,
            matched_asset: None,
            error: Some("Use the official download page for this app.".into()),
        };
    }

    let Some(ref repo_slug) = entry.github_repo else {
        return AppHubReleaseInfo {
            app_id: entry.id,
            available: false,
            tag_name: None,
            release_url: Some(entry.official_download_url),
            published_at: None,
            matched_asset: None,
            error: Some("No GitHub repository configured for this app.".into()),
        };
    };

    let (owner, repo) = match validate_github_repo_slug(repo_slug) {
        Ok(pair) => pair,
        Err(err) => {
            return AppHubReleaseInfo {
                app_id: entry.id,
                available: false,
                tag_name: None,
                release_url: None,
                published_at: None,
                matched_asset: None,
                error: Some(err.to_string()),
            };
        }
    };

    let api_url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
    let resp = match client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return AppHubReleaseInfo {
                app_id: entry.id,
                available: false,
                tag_name: None,
                release_url: Some(entry.official_download_url),
                published_at: None,
                matched_asset: None,
                error: Some(format!("GitHub API request failed: {e}")),
            };
        }
    };

    if !resp.status().is_success() {
        return AppHubReleaseInfo {
            app_id: entry.id,
            available: false,
            tag_name: None,
            release_url: Some(entry.official_download_url),
            published_at: None,
            matched_asset: None,
            error: Some(format!("GitHub API returned HTTP {}.", resp.status())),
        };
    }

    let release: GithubRelease = match resp.json().await {
        Ok(r) => r,
        Err(e) => {
            return AppHubReleaseInfo {
                app_id: entry.id,
                available: false,
                tag_name: None,
                release_url: Some(entry.official_download_url),
                published_at: None,
                matched_asset: None,
                error: Some(format!("Invalid GitHub release JSON: {e}")),
            };
        }
    };

    let assets: Vec<AppHubAssetInfo> = release
        .assets
        .into_iter()
        .map(|a| AppHubAssetInfo {
            name: a.name,
            download_url: a.browser_download_url,
            size_bytes: a.size,
            matched_abi: None,
            sha256: extract_sha256_digest(a.digest.as_deref()),
        })
        .collect();

    let matched_asset = match_release_asset(&entry, &assets, &supported_abis);
    AppHubReleaseInfo {
        app_id: entry.id,
        available: matched_asset.is_some(),
        tag_name: Some(release.tag_name),
        release_url: Some(release.html_url),
        published_at: release.published_at,
        error: matched_asset
            .is_none()
            .then(|| "No compatible APK found for this release.".into()),
        matched_asset,
    }
}

/// Checks latest GitHub Releases in parallel (bounded concurrency) using a shared HTTP pool.
/// Per-app errors are non-fatal and returned inline while preserving catalog order.
pub async fn check_app_hub_updates(
    resource_dir: Option<&Path>,
    supported_abis: &[String],
    app_ids: Option<&[String]>,
) -> Result<Vec<AppHubReleaseInfo>, AppsError> {
    let catalog = fetch_app_hub_catalog(resource_dir)?;
    let client = shared_api_client()?.clone();
    let abis = Arc::new(supported_abis.to_vec());

    let targets: Vec<AppHubEntry> = catalog
        .apps
        .into_iter()
        .filter(|app| match app_ids {
            Some(ids) if !ids.is_empty() => ids.iter().any(|id| id == &app.id),
            _ => true,
        })
        .collect();

    let semaphore = Arc::new(Semaphore::new(HUB_CHECK_CONCURRENCY));
    let mut join_set = JoinSet::new();

    for (idx, entry) in targets.into_iter().enumerate() {
        let sem = Arc::clone(&semaphore);
        let client_clone = client.clone();
        let abis_clone = Arc::clone(&abis);
        join_set.spawn(async move {
            let _permit = sem.acquire_owned().await;
            let info = check_single_entry(client_clone, entry, abis_clone).await;
            (idx, info)
        });
    }

    let mut indexed_results = Vec::new();
    while let Some(res) = join_set.join_next().await {
        if let Ok(pair) = res {
            indexed_results.push(pair);
        }
    }
    indexed_results.sort_by_key(|(idx, _)| *idx);
    Ok(indexed_results.into_iter().map(|(_, info)| info).collect())
}

/// Guard that always removes the downloaded temporary APK file on drop.
struct TempApkGuard(PathBuf);

impl Drop for TempApkGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn hex_encode_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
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

/// Verifies that an initial GitHub APK download URL is strictly pinned to the catalog entry's
/// `https://github.com/<owner>/<repo>/releases/download/...` path.
pub fn verify_catalog_repo_download_url(url: &Url, repo_slug: &str) -> Result<(), AppsError> {
    let (owner, repo) = validate_github_repo_slug(repo_slug)?;
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if host != "github.com" {
        return Err(AppsError::InvalidInput(format!(
            "Catalog app download URL must originate from https://github.com/{owner}/{repo}/releases/download/."
        )));
    }
    let expected_prefix = format!("/{owner}/{repo}/releases/download/").to_ascii_lowercase();
    if !url
        .path()
        .to_ascii_lowercase()
        .starts_with(&expected_prefix)
    {
        return Err(AppsError::InvalidInput(format!(
            "Download URL path does not match official repository '{owner}/{repo}'."
        )));
    }
    Ok(())
}

fn verify_catalog_download(
    catalog: &AppHubCatalog,
    app_id: &str,
    url: &Url,
) -> Result<(), AppsError> {
    let repo = catalog
        .apps
        .iter()
        .find(|entry| entry.id == app_id)
        .filter(|entry| entry.has_github_release_apks && !entry.needs_verification)
        .and_then(|entry| entry.github_repo.as_deref())
        .ok_or_else(|| {
            AppsError::InvalidInput("Direct installation unavailable for this app.".into())
        })?;
    verify_catalog_repo_download_url(url, repo)
}

/// Download a reviewed catalog app, check its size and any supplied digest,
/// install it on the TV and remove the temporary APK.
#[allow(clippy::too_many_arguments)]
pub async fn download_and_install_app(
    runner: &AdbRunner,
    serial: &str,
    resource_dir: Option<&Path>,
    app_id: &str,
    asset_url: &str,
    expected_sha256: Option<&str>,
    temp_dir: &Path,
    supported_abis: &[String],
    low_space_warning: bool,
    on_progress: Option<InstallProgressCallback>,
) -> Result<ApkInstallResult, AppsError> {
    let job_id = Uuid::new_v4().to_string();
    let validated_url = validate_download_url(asset_url).inspect_err(|e| {
        emit_progress(
            &on_progress,
            &job_id,
            InstallPhase::Error,
            None,
            e.to_string(),
        );
    })?;

    fetch_app_hub_catalog(resource_dir)
        .and_then(|catalog| verify_catalog_download(&catalog, app_id, &validated_url))
        .inspect_err(|e| {
            emit_progress(
                &on_progress,
                &job_id,
                InstallPhase::Error,
                None,
                e.to_string(),
            );
        })?;

    fs::create_dir_all(temp_dir).map_err(|e| {
        AppsError::Storage(format!(
            "Failed to create temporary download directory {}: {e}",
            temp_dir.display()
        ))
    })?;

    let safe_app_id: String = app_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(40)
        .collect();
    let tmp_path = temp_dir.join(format!("tvstudio-{safe_app_id}-{}.apk", Uuid::new_v4()));
    let _guard = TempApkGuard(tmp_path.clone());

    emit_progress(
        &on_progress,
        &job_id,
        InstallPhase::Downloading,
        Some(0.0),
        format!("Downloading {app_id}..."),
    );

    let client = shared_download_client()?;
    let mut response = client.get(validated_url).send().await.map_err(|e| {
        let msg = format!("Download failed: {e}");
        emit_progress(&on_progress, &job_id, InstallPhase::Error, None, &msg);
        AppsError::Network(msg)
    })?;

    if !response.status().is_success() {
        let msg = format!("Download server returned HTTP {}.", response.status());
        emit_progress(&on_progress, &job_id, InstallPhase::Error, None, &msg);
        return Err(AppsError::Network(msg));
    }

    // Double-check final URL after redirects against allowlist.
    validate_download_url(response.url().as_str())?;

    let total_size = response.content_length();
    if let Some(len) = total_size {
        if len > MAX_APK_DOWNLOAD_BYTES {
            let msg = "APK download exceeds the 500 MiB safety limit.".to_string();
            emit_progress(&on_progress, &job_id, InstallPhase::Error, None, &msg);
            return Err(AppsError::InvalidInput(msg));
        }
    }

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts
        .open(&tmp_path)
        .map_err(|e| AppsError::Storage(format!("Failed to create temporary APK file: {e}")))?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_pct: f32 = -1.0;

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| AppsError::Network(format!("Download interrupted: {e}")))?
    {
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if downloaded > MAX_APK_DOWNLOAD_BYTES {
            let msg = "APK download exceeded the 500 MiB safety limit and was aborted.".to_string();
            emit_progress(&on_progress, &job_id, InstallPhase::Error, None, &msg);
            return Err(AppsError::InvalidInput(msg));
        }
        file.write_all(&chunk)
            .map_err(|e| AppsError::Storage(format!("Failed to write APK chunk: {e}")))?;
        hasher.update(&chunk);

        if let Some(total) = total_size.filter(|t| *t > 0) {
            let pct = ((downloaded as f64 / total as f64) * 100.0).min(100.0) as f32;
            if pct - last_pct >= 2.0 || pct >= 100.0 {
                last_pct = pct;
                emit_progress(
                    &on_progress,
                    &job_id,
                    InstallPhase::Downloading,
                    Some(pct.round()),
                    format!("Downloading {app_id} ({:.0}%)...", pct),
                );
            }
        }
    }

    file.sync_all()
        .map_err(|e| AppsError::Storage(format!("Failed to flush downloaded APK: {e}")))?;
    drop(file);

    if let Some(expected) = expected_sha256.filter(|s| !s.trim().is_empty()) {
        emit_progress(
            &on_progress,
            &job_id,
            InstallPhase::Verifying,
            Some(10.0),
            "Verifying SHA-256 checksum...",
        );
        let actual_hex = hex_encode_lower(&hasher.finalize());
        verify_sha256_hex(&actual_hex, expected).inspect_err(|e| {
            emit_progress(
                &on_progress,
                &job_id,
                InstallPhase::Error,
                None,
                e.to_string(),
            );
        })?;
    }

    install_local_apk(
        runner,
        serial,
        &tmp_path,
        false,
        supported_abis,
        low_space_warning,
        Some(job_id),
        on_progress,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_download_url_allowlist_and_https() {
        assert!(validate_download_url(
            "https://github.com/yuliskov/SmartTube/releases/download/24.0/app.apk"
        )
        .is_ok());
        assert!(validate_download_url(
            "https://objects.githubusercontent.com/github-production-release-asset/123"
        )
        .is_ok());
        assert!(validate_download_url("https://release-assets.githubusercontent.com/abc").is_ok());

        // Block HTTP, spoofed subdomains, arbitrary hosts, userinfo, non-443 ports
        assert!(validate_download_url("http://github.com/a/b.apk").is_err());
        assert!(validate_download_url("https://github.com.evil.com/a.apk").is_err());
        assert!(validate_download_url("https://evil.com/app.apk").is_err());
        assert!(validate_download_url("https://user:pass@github.com/a.apk").is_err());
        assert!(validate_download_url("https://github.com:8443/a.apk").is_err());
        assert!(validate_download_url("file:///etc/passwd").is_err());
    }

    #[test]
    fn validates_github_repo_slugs() {
        assert_eq!(
            validate_github_repo_slug("jellyfin/jellyfin-androidtv").unwrap(),
            ("jellyfin".into(), "jellyfin-androidtv".into())
        );
        assert!(validate_github_repo_slug("../evil/repo").is_err());
        assert!(validate_github_repo_slug("owner/repo/extra").is_err());
        assert!(validate_github_repo_slug("onlyowner").is_err());
        assert!(validate_github_repo_slug("owner/repo?foo=bar").is_err());
    }

    #[test]
    fn enforces_single_token_anchored_pattern_matching() {
        assert!(pattern_matches("^foo$", "foo"));
        assert!(!pattern_matches("^foo$", "foobar"));
        assert!(!pattern_matches("^foo$", "barfoo"));
        assert!(pattern_matches(
            "^SmartTube_stable_.*\\.apk$",
            "SmartTube_stable_24.0_arm64-v8a.apk"
        ));
        assert!(!pattern_matches(
            "^SmartTube_stable_.*\\.apk$",
            "SmartTube_stable_24.0.apk.sha256"
        ));
    }

    #[test]
    fn verifies_catalog_repo_download_url_pinning() {
        let ok_url = validate_download_url(
            "https://github.com/jellyfin/jellyfin-androidtv/releases/download/v0.18.0/jellyfin-androidtv-v0.18.0-release.apk",
        )
        .unwrap();
        assert!(verify_catalog_repo_download_url(&ok_url, "jellyfin/jellyfin-androidtv").is_ok());

        let wrong_repo =
            validate_download_url("https://github.com/evil/fake/releases/download/v1.0/app.apk")
                .unwrap();
        assert!(
            verify_catalog_repo_download_url(&wrong_repo, "jellyfin/jellyfin-androidtv").is_err()
        );

        let wrong_host = validate_download_url(
            "https://objects.githubusercontent.com/jellyfin/jellyfin-androidtv/releases/download/v1.0/app.apk",
        )
        .unwrap();
        assert!(
            verify_catalog_repo_download_url(&wrong_host, "jellyfin/jellyfin-androidtv").is_err()
        );
    }

    #[test]
    fn verifies_sha256_digests() {
        let h = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert!(verify_sha256_hex(h, h).is_ok());
        assert!(verify_sha256_hex(h, &format!("sha256:{}", h.to_uppercase())).is_ok());
        assert!(verify_sha256_hex(
            h,
            "0000000000000000000000000000000000000000000000000000000000000000"
        )
        .is_err());
        assert!(verify_sha256_hex(h, "not-a-hash").is_err());
    }

    #[test]
    fn matches_release_assets_by_abi_and_exclusions() {
        let entry = AppHubEntry {
            id: "smarttube".into(),
            name: "SmartTube".into(),
            package_id: "com.teamsmart.videomanager.tv".into(),
            category: "video-streaming".into(),
            summary: "".into(),
            description: "".into(),
            license: "GPL-3.0".into(),
            github_repo: Some("yuliskov/SmartTube".into()),
            upstream_repo_url: None,
            homepage: "".into(),
            official_download_url: "".into(),
            has_github_release_apks: true,
            release_channel: Some("stable".into()),
            asset_matching: Some(AssetMatching {
                preferred_patterns: vec!["^SmartTube_stable_.*\\.apk$".into()],
                exclude_patterns: vec!["beta".into(), "debug".into()],
                abi_patterns: BTreeMap::from([
                    ("arm64-v8a".into(), "arm64-v8a\\.apk$".into()),
                    ("armeabi-v7a".into(), "armeabi-v7a\\.apk$".into()),
                    ("universal".into(), "universal\\.apk$".into()),
                ]),
            }),
            sha256_source: None,
            min_android_sdk: Some(21),
            tv_leanback_native: true,
            needs_verification: false,
            verify_note: None,
        };

        let assets = vec![
            AppHubAssetInfo {
                name: "SmartTube_beta_24.0_arm64-v8a.apk".into(),
                download_url: "https://github.com/a".into(),
                size_bytes: 10,
                matched_abi: None,
                sha256: None,
            },
            AppHubAssetInfo {
                name: "SmartTube_stable_24.0_arm64-v8a.apk".into(),
                download_url: "https://github.com/b".into(),
                size_bytes: 10,
                matched_abi: None,
                sha256: Some("abc".into()),
            },
            AppHubAssetInfo {
                name: "SmartTube_stable_24.0_armeabi-v7a.apk".into(),
                download_url: "https://github.com/c".into(),
                size_bytes: 10,
                matched_abi: None,
                sha256: None,
            },
            AppHubAssetInfo {
                name: "SmartTube_stable_24.0_universal.apk".into(),
                download_url: "https://github.com/d".into(),
                size_bytes: 10,
                matched_abi: None,
                sha256: None,
            },
        ];

        let picked_v7 = match_release_asset(&entry, &assets, &["armeabi-v7a".into()]).unwrap();
        assert_eq!(picked_v7.name, "SmartTube_stable_24.0_armeabi-v7a.apk");
        assert_eq!(picked_v7.matched_abi.as_deref(), Some("armeabi-v7a"));

        let picked_univ = match_release_asset(&entry, &assets, &["x86_64".into()]).unwrap();
        assert_eq!(picked_univ.name, "SmartTube_stable_24.0_universal.apk");
        assert_eq!(picked_univ.matched_abi.as_deref(), Some("universal"));
    }

    fn catalog_fixture() -> AppHubCatalog {
        serde_json::from_str(include_str!("../../../resources/catalogs/apps.json")).unwrap()
    }

    #[test]
    fn refuses_unreviewed_unknown_and_external_installs() {
        let mut catalog = catalog_fixture();
        let url =
            Url::parse("https://github.com/yuliskov/SmartTube/releases/download/32.99s/app.apk")
                .unwrap();
        assert!(verify_catalog_download(&catalog, "smarttube", &url).is_ok());
        assert!(verify_catalog_download(&catalog, "unknown", &url).is_err());
        let external =
            Url::parse("https://github.com/xbmc/xbmc/releases/download/test/app.apk").unwrap();
        assert!(verify_catalog_download(&catalog, "kodi", &external).is_err());
        catalog
            .apps
            .iter_mut()
            .find(|a| a.id == "smarttube")
            .unwrap()
            .needs_verification = true;
        assert!(verify_catalog_download(&catalog, "smarttube", &url).is_err());
    }

    #[test]
    fn selects_current_release_assets_without_guessing_an_abi() {
        let catalog = catalog_fixture();
        for (id, name, abi) in [
            (
                "smarttube",
                "SmartTube_stable_32.99_arm64-v8a.apk",
                "arm64-v8a",
            ),
            (
                "projectivy-launcher",
                "ProjectivyLauncher-4.74-c101-xda-release.apk",
                "universal",
            ),
            ("aerial-views", "aerial-views-1.9.1.apk", "universal"),
            (
                "nova-video-player",
                "org.courville.nova-2678156-6.6.16-20261218.2236-x86_64-release.apk",
                "x86_64",
            ),
            (
                "jellyfin-androidtv",
                "jellyfin-androidtv-v0.20.2-release.apk",
                "universal",
            ),
        ] {
            let entry = catalog.apps.iter().find(|a| a.id == id).unwrap();
            let assets = [AppHubAssetInfo {
                name: name.into(),
                download_url: String::new(),
                size_bytes: 42,
                matched_abi: None,
                sha256: None,
            }];
            let selected = match_release_asset(entry, &assets, &[abi.into()]).unwrap();
            assert_eq!(selected.matched_abi.as_deref(), Some(abi));
            assert_eq!(
                match_release_asset(entry, &assets, &["x86".into()]).is_some(),
                abi == "universal"
            );
        }
    }

    #[test]
    fn loads_real_bundled_apps_catalog() {
        let catalog = fetch_app_hub_catalog(None).unwrap();
        assert_eq!(catalog.schema_version, 1);
        assert!(catalog.apps.len() >= 7);
    }
}
