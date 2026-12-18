use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::adb::{validate_serial, AdbRunner};

use super::CustomizeError;

const MAX_URI_LEN: usize = 2048;
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(10);

const SMARTTUBE_PACKAGES: &[&str] = &[
    "org.smarttube.stable",
    "com.teamsmart.videomanager.tv",
    "org.smarttube.beta",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchDeepLinkResult {
    pub launched: bool,
    pub final_uri: String,
    pub target_package: Option<String>,
}

/// Strictly validates a deep-link URI against an explicit scheme allowlist (`https://`, `http://`, `vnd.youtube:`)
/// and rejects control characters, whitespace, and dangerous schemes (`file://`, `content://`, `javascript:`, `intent://`).
pub fn validate_deep_link_uri(raw: &str) -> Result<String, CustomizeError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CustomizeError::InvalidInput(
            "Enter a URL or YouTube link to send to your TV.".to_string(),
        ));
    }
    if trimmed.len() > MAX_URI_LEN {
        return Err(CustomizeError::InvalidInput(format!(
            "URL exceeds maximum allowed length of {MAX_URI_LEN} characters."
        )));
    }
    if trimmed
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\0')
    {
        return Err(CustomizeError::InvalidInput(
            "URL cannot contain whitespace or control characters.".to_string(),
        ));
    }

    let lower = trimmed.to_ascii_lowercase();
    if let Some(after_scheme) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    {
        let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
        if authority.is_empty() || authority.starts_with('-') {
            return Err(CustomizeError::InvalidInput(
                "URL must include a valid host name.".to_string(),
            ));
        }
        return Ok(trimmed.to_string());
    }

    if let Some(rest) = lower.strip_prefix("vnd.youtube:") {
        if rest.is_empty() {
            return Err(CustomizeError::InvalidInput(
                "Invalid vnd.youtube: deep-link URI.".to_string(),
            ));
        }
        return Ok(trimmed.to_string());
    }

    Err(CustomizeError::InvalidInput(
        "Only https://, http://, and vnd.youtube: links are allowed.".to_string(),
    ))
}

/// POSIX single-quote wrapper so remote Android `/system/bin/sh` never evaluates metacharacters.
pub fn escape_shell_single_quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for ch in value.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

/// Extracts a valid YouTube video ID only when the URI host itself is an official YouTube host
/// (`youtube.com`, `www.youtube.com`, `m.youtube.com`, or `youtu.be`).
pub fn extract_youtube_video_id(uri: &str) -> Option<String> {
    let lower = uri.to_ascii_lowercase();
    let after_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let scheme_len = lower.len() - after_scheme.len();
    let orig_after_scheme = &uri[scheme_len..];

    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    let host = authority.split(':').next().unwrap_or("");
    let path_and_query = &orig_after_scheme[authority_end..];
    let path_and_query_lower = &after_scheme[authority_end..];

    let candidate = if host == "youtu.be" {
        let rest = path_and_query.strip_prefix('/')?;
        rest.split(['?', '&', '#', '/']).next()
    } else if matches!(host, "youtube.com" | "www.youtube.com" | "m.youtube.com") {
        if path_and_query_lower.starts_with("/shorts/") {
            let rest = &path_and_query["/shorts/".len()..];
            rest.split(['?', '&', '#', '/']).next()
        } else if path_and_query_lower.starts_with("/watch") {
            let (_, query) = path_and_query.split_once('?')?;
            query
                .split(['&', '#'])
                .find_map(|pair| pair.strip_prefix("v="))
        } else {
            None
        }
    } else {
        None
    }?;

    if (6..=20).contains(&candidate.len())
        && candidate
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        Some(candidate.to_string())
    } else {
        None
    }
}

async fn find_installed_smarttube(runner: &AdbRunner, serial: &str) -> Option<String> {
    let out = runner
        .shell_allow_nonzero(serial, &["pm", "list", "packages", "-e"], LAUNCH_TIMEOUT)
        .await
        .ok()?;
    for pkg in SMARTTUBE_PACKAGES {
        let needle = format!("package:{pkg}");
        if out.stdout.lines().any(|line| line.trim() == needle) {
            return Some((*pkg).to_string());
        }
    }
    None
}

/// Launches a validated URL/deep-link on the TV using `am start -a android.intent.action.VIEW -d <quoted-uri>`.
/// Optionally targets SmartTube when `prefer_smarttube` is enabled and the URI is a YouTube link.
pub async fn launch_deep_link(
    runner: &AdbRunner,
    serial: &str,
    uri: &str,
    prefer_smarttube: bool,
) -> Result<LaunchDeepLinkResult, CustomizeError> {
    let clean_serial = validate_serial(serial)?;
    let validated_uri = validate_deep_link_uri(uri)?;

    let (final_uri, target_package) = if prefer_smarttube {
        if let Some(video_id) = extract_youtube_video_id(&validated_uri) {
            if let Some(pkg) = find_installed_smarttube(runner, &clean_serial).await {
                (
                    format!("https://www.youtube.com/watch?v={video_id}"),
                    Some(pkg),
                )
            } else {
                (validated_uri, None)
            }
        } else {
            (validated_uri, None)
        }
    } else {
        (validated_uri, None)
    };

    let quoted_uri = escape_shell_single_quoted(&final_uri);
    let mut args = vec!["am", "start", "-a", "android.intent.action.VIEW"];
    if let Some(ref pkg) = target_package {
        args.push("-p");
        args.push(pkg.as_str());
    }
    args.push("-d");
    args.push(&quoted_uri);

    let out = runner.shell(&clean_serial, &args, LAUNCH_TIMEOUT).await?;
    let combined = format!("{}\n{}", out.stdout, out.stderr).to_ascii_lowercase();
    if combined.contains("error:") && !combined.contains("warning:") {
        return Err(CustomizeError::CommandFailed(format!(
            "TV failed to open link: {}",
            out.stdout.trim()
        )));
    }

    Ok(LaunchDeepLinkResult {
        launched: true,
        final_uri,
        target_package,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_only_safe_deep_link_schemes() {
        assert_eq!(
            validate_deep_link_uri("https://www.youtube.com/watch?v=dQw4w9WgXcQ").unwrap(),
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );
        assert_eq!(
            validate_deep_link_uri("http://example.com/stream").unwrap(),
            "http://example.com/stream"
        );
        assert_eq!(
            validate_deep_link_uri("vnd.youtube:dQw4w9WgXcQ").unwrap(),
            "vnd.youtube:dQw4w9WgXcQ"
        );

        assert!(validate_deep_link_uri("").is_err());
        assert!(validate_deep_link_uri("file:///etc/passwd").is_err());
        assert!(validate_deep_link_uri("content://settings/secure").is_err());
        assert!(validate_deep_link_uri("javascript:alert(1)").is_err());
        assert!(validate_deep_link_uri("intent://scan/#Intent;end").is_err());
        assert!(validate_deep_link_uri("https://example.com/a b").is_err());
        assert!(validate_deep_link_uri("https://example.com/a\nb").is_err());
        assert!(validate_deep_link_uri("https://-badhost/x").is_err());
        assert!(validate_deep_link_uri(&format!("https://a.com/{}", "x".repeat(2100))).is_err());
    }

    #[test]
    fn single_quotes_uris_against_shell_injection() {
        let evil = "https://example.com/?a=$(id)&b='`whoami`;|";
        let quoted = escape_shell_single_quoted(evil);
        assert_eq!(quoted, "'https://example.com/?a=$(id)&b='\\''`whoami`;|'");
    }

    #[test]
    fn extracts_youtube_video_ids_from_common_urls() {
        assert_eq!(
            extract_youtube_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=10"),
            Some("dQw4w9WgXcQ".into())
        );
        assert_eq!(
            extract_youtube_video_id("https://youtu.be/dQw4w9WgXcQ?si=abc"),
            Some("dQw4w9WgXcQ".into())
        );
        assert_eq!(
            extract_youtube_video_id("https://youtube.com/shorts/abcDEF12345"),
            Some("abcDEF12345".into())
        );
        assert_eq!(extract_youtube_video_id("https://example.com/video"), None);
        assert_eq!(
            extract_youtube_video_id("https://evil.example/?x=youtube.com/watch?v=dQw4w9WgXcQ"),
            None
        );
        assert_eq!(
            extract_youtube_video_id("https://evil.youtu.be/dQw4w9WgXcQ"),
            None
        );
        assert_eq!(
            extract_youtube_video_id("https://youtube.com/watch?v=bad$(id)"),
            None
        );
    }
}
