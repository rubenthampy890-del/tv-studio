use std::time::Duration;

use crate::adb::{validate_serial, AdbRunner};

use super::keys::{resolve_key_code, KeyCodeInput};
use super::RemoteError;

pub const DEFAULT_SWIPE_DURATION_MS: u32 = 250;
pub const MIN_SWIPE_DURATION_MS: u32 = 50;
pub const MAX_SWIPE_DURATION_MS: u32 = 5000;
pub const MAX_INPUT_TEXT_LEN: usize = 512;
pub const MAX_COORD: f64 = 16_384.0;
const INPUT_CMD_TIMEOUT: Duration = Duration::from_secs(8);

/// Escapes printable ASCII text for Android's `adb shell input text <arg>`.
///
/// Because `adbd` forwards `shell` arguments through remote `/system/bin/sh -c`,
/// spaces are encoded as `%s` (for Android `Input.java`) and the entire payload is
/// POSIX single-quoted with embedded single quotes escaped as `'\''`. This neutralizes
/// all shell metacharacters (`;`, `|`, `&`, `$`, backticks, parens, redirects, quotes,
/// globs, backslashes, etc.) while rejecting control characters and non-ASCII text.
pub fn escape_android_input_text(text: &str) -> Result<String, RemoteError> {
    if text.is_empty() {
        return Err(RemoteError::InvalidInput(
            "Text input cannot be empty.".to_string(),
        ));
    }
    if text.chars().count() > MAX_INPUT_TEXT_LEN {
        return Err(RemoteError::InvalidInput(format!(
            "Text input is too long (maximum {MAX_INPUT_TEXT_LEN} characters)."
        )));
    }
    for ch in text.chars() {
        if ch.is_control() || matches!(ch, '\r' | '\n' | '\0') {
            return Err(RemoteError::InvalidInput(
                "Text input cannot contain newlines or control characters.".to_string(),
            ));
        }
        if !ch.is_ascii() {
            return Err(RemoteError::InvalidInput(
                "Android `input text` supports printable ASCII characters only.".to_string(),
            ));
        }
    }

    let mut escaped = String::with_capacity(text.len() + 2);
    escaped.push('\'');
    for ch in text.chars() {
        match ch {
            ' ' => escaped.push_str("%s"),
            '\'' => escaped.push_str("'\\''"),
            other => escaped.push(other),
        }
    }
    escaped.push('\'');
    Ok(escaped)
}

/// Validates a touch coordinate is finite, non-negative, and within display bounds.
pub fn validate_coord(value: f64, label: &str) -> Result<u32, RemoteError> {
    if !value.is_finite() {
        return Err(RemoteError::InvalidInput(format!(
            "Coordinate '{label}' must be a finite number."
        )));
    }
    if value < 0.0 || value > MAX_COORD {
        return Err(RemoteError::InvalidInput(format!(
            "Coordinate '{label}' must be between 0 and {MAX_COORD}."
        )));
    }
    Ok(value.round() as u32)
}

/// Clamps swipe duration to `50..=5000` ms (defaults to `250` ms).
pub fn clamp_swipe_duration(duration_ms: Option<u32>) -> u32 {
    duration_ms
        .unwrap_or(DEFAULT_SWIPE_DURATION_MS)
        .clamp(MIN_SWIPE_DURATION_MS, MAX_SWIPE_DURATION_MS)
}

/// Sends an Android TV key event (`adb -s <serial> shell input keyevent <code>`).
pub async fn send_key_event(
    runner: &AdbRunner,
    serial: &str,
    key: &KeyCodeInput,
) -> Result<(), RemoteError> {
    let clean_serial = validate_serial(serial)?;
    let code = resolve_key_code(key)?.to_string();
    runner
        .shell(
            &clean_serial,
            &["input", "keyevent", &code],
            INPUT_CMD_TIMEOUT,
        )
        .await?;
    Ok(())
}

/// Sends shell-safe ASCII text input to the focused field on the TV.
pub async fn send_text_input(
    runner: &AdbRunner,
    serial: &str,
    text: &str,
) -> Result<(), RemoteError> {
    let clean_serial = validate_serial(serial)?;
    let escaped = escape_android_input_text(text)?;
    runner
        .shell(
            &clean_serial,
            &["input", "text", &escaped],
            INPUT_CMD_TIMEOUT,
        )
        .await?;
    Ok(())
}

/// Sends a single tap event (`adb -s <serial> shell input tap <x> <y>`).
pub async fn send_tap(runner: &AdbRunner, serial: &str, x: f64, y: f64) -> Result<(), RemoteError> {
    let clean_serial = validate_serial(serial)?;
    let xi = validate_coord(x, "x")?.to_string();
    let yi = validate_coord(y, "y")?.to_string();
    runner
        .shell(
            &clean_serial,
            &["input", "tap", &xi, &yi],
            INPUT_CMD_TIMEOUT,
        )
        .await?;
    Ok(())
}

/// Sends a swipe gesture (`adb -s <serial> shell input swipe <x1> <y1> <x2> <y2> <duration_ms>`).
pub async fn send_swipe(
    runner: &AdbRunner,
    serial: &str,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    duration_ms: Option<u32>,
) -> Result<(), RemoteError> {
    let clean_serial = validate_serial(serial)?;
    let x1s = validate_coord(x1, "x1")?.to_string();
    let y1s = validate_coord(y1, "y1")?.to_string();
    let x2s = validate_coord(x2, "x2")?.to_string();
    let y2s = validate_coord(y2, "y2")?.to_string();
    let dur = clamp_swipe_duration(duration_ms).to_string();
    runner
        .shell(
            &clean_serial,
            &["input", "swipe", &x1s, &y1s, &x2s, &y2s, &dur],
            INPUT_CMD_TIMEOUT,
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_spaces_and_single_quotes_for_android_sh() {
        assert_eq!(
            escape_android_input_text("hello world").unwrap(),
            "'hello%sworld'"
        );
        assert_eq!(
            escape_android_input_text("it's ok").unwrap(),
            "'it'\\''s%sok'"
        );
        assert_eq!(escape_android_input_text("'").unwrap(), "''\\'''");
    }

    #[test]
    fn neutralizes_all_shell_metacharacters() {
        let payload = ";|&$`()<>\\\"'*?~#![]{}";
        let escaped = escape_android_input_text(payload).unwrap();
        // Wrapped in single quotes; the only unquoted segment is the escaped literal single quote.
        assert_eq!(escaped, "';|&$`()<>\\\"'\\''*?~#![]{}'");

        let injection = "foo; rm -rf / && $(reboot) `id`";
        let safe = escape_android_input_text(injection).unwrap();
        assert_eq!(safe, "'foo;%srm%s-rf%s/%s&&%s$(reboot)%s`id`'");
    }

    #[test]
    fn rejects_empty_control_non_ascii_and_oversized_text() {
        assert!(escape_android_input_text("").is_err());
        assert!(escape_android_input_text("line1\nline2").is_err());
        assert!(escape_android_input_text("line1\rline2").is_err());
        assert!(escape_android_input_text("null\0byte").is_err());
        assert!(escape_android_input_text("tab\there").is_err());
        assert!(escape_android_input_text("café").is_err());
        assert!(escape_android_input_text(&"a".repeat(MAX_INPUT_TEXT_LEN + 1)).is_err());
        assert!(escape_android_input_text(&"a".repeat(MAX_INPUT_TEXT_LEN)).is_ok());
    }

    #[test]
    fn validates_coords_and_clamps_swipe_duration() {
        assert_eq!(validate_coord(0.0, "x").unwrap(), 0);
        assert_eq!(validate_coord(1919.6, "x").unwrap(), 1920);
        assert_eq!(validate_coord(MAX_COORD, "x").unwrap(), 16_384);

        assert!(validate_coord(-1.0, "x").is_err());
        assert!(validate_coord(f64::NAN, "x").is_err());
        assert!(validate_coord(f64::INFINITY, "x").is_err());
        assert!(validate_coord(MAX_COORD + 1.0, "x").is_err());

        assert_eq!(clamp_swipe_duration(None), DEFAULT_SWIPE_DURATION_MS);
        assert_eq!(clamp_swipe_duration(Some(10)), MIN_SWIPE_DURATION_MS);
        assert_eq!(clamp_swipe_duration(Some(99_999)), MAX_SWIPE_DURATION_MS);
        assert_eq!(clamp_swipe_duration(Some(600)), 600);
    }
}
