use serde::{Deserialize, Serialize};

use super::RemoteError;

/// Highest accepted numeric Android keycode (covers API 34/35 TV & media keycodes).
pub const MAX_ANDROID_KEYCODE: u32 = 400;

/// Input key representation accepted by `send_key_event` (`number | string` per `IPC_CONTRACT.md`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum KeyCodeInput {
    Numeric(u32),
    Named(String),
}

/// Validates and maps a numeric or named Android TV key into its numeric `KEYCODE_*` value.
pub fn resolve_key_code(input: &KeyCodeInput) -> Result<u32, RemoteError> {
    match input {
        KeyCodeInput::Numeric(code) => {
            if *code == 0 || *code > MAX_ANDROID_KEYCODE {
                return Err(RemoteError::InvalidInput(format!(
                    "Android keycode {code} is out of range (expected 1..={MAX_ANDROID_KEYCODE})."
                )));
            }
            Ok(*code)
        }
        KeyCodeInput::Named(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(RemoteError::InvalidInput(
                    "Key name cannot be empty.".to_string(),
                ));
            }
            let normalized = trimmed.to_ascii_uppercase().replace('-', "_");
            let stripped = normalized.strip_prefix("KEYCODE_").unwrap_or(&normalized);

            let code = match stripped {
                "UP" | "DPAD_UP" => 19,
                "DOWN" | "DPAD_DOWN" => 20,
                "LEFT" | "DPAD_LEFT" => 21,
                "RIGHT" | "DPAD_RIGHT" => 22,
                "OK" | "CENTER" | "DPAD_CENTER" | "SELECT" => 23,
                "ENTER" => 66,
                "BACK" => 4,
                "HOME" => 3,
                "MENU" => 82,
                "VOL_UP" | "VOLUME_UP" => 24,
                "VOL_DOWN" | "VOLUME_DOWN" => 25,
                "MUTE" | "VOLUME_MUTE" => 164,
                "POWER" => 26,
                "PLAY_PAUSE" | "MEDIA_PLAY_PAUSE" => 85,
                "PLAY" | "MEDIA_PLAY" => 126,
                "PAUSE" | "MEDIA_PAUSE" => 127,
                "STOP" | "MEDIA_STOP" => 86,
                "REWIND" | "MEDIA_REWIND" => 89,
                "FAST_FORWARD" | "MEDIA_FAST_FORWARD" => 90,
                "NEXT" | "MEDIA_NEXT" => 87,
                "PREV" | "PREVIOUS" | "MEDIA_PREVIOUS" => 88,
                "SEARCH" => 84,
                "SETTINGS" => 176,
                "CHANNEL_UP" => 166,
                "CHANNEL_DOWN" => 167,
                "DEL" | "BACKSPACE" => 67,
                "SPACE" => 62,
                "TAB" => 61,
                "ESCAPE" | "ESC" => 111,
                "INFO" => 165,
                "GUIDE" => 172,
                "SLEEP" => 223,
                "WAKEUP" => 224,
                _ => {
                    return Err(RemoteError::InvalidInput(format!(
                        "Unknown Android TV key name '{trimmed}'."
                    )));
                }
            };

            Ok(code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_common_named_keys_and_aliases() {
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("UP".into())).unwrap(),
            19
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("dpad_down".into())).unwrap(),
            20
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("KEYCODE_LEFT".into())).unwrap(),
            21
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("right".into())).unwrap(),
            22
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("OK".into())).unwrap(),
            23
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("DPAD_CENTER".into())).unwrap(),
            23
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("ENTER".into())).unwrap(),
            66
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("BACK".into())).unwrap(),
            4
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("HOME".into())).unwrap(),
            3
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("VOL_UP".into())).unwrap(),
            24
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("VOL_DOWN".into())).unwrap(),
            25
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("MUTE".into())).unwrap(),
            164
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("POWER".into())).unwrap(),
            26
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("PLAY-PAUSE".into())).unwrap(),
            85
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("KEYCODE_CHANNEL_UP".into())).unwrap(),
            166
        );
        assert_eq!(
            resolve_key_code(&KeyCodeInput::Named("BACKSPACE".into())).unwrap(),
            67
        );
    }

    #[test]
    fn validates_numeric_and_rejects_unknown_keys() {
        assert_eq!(resolve_key_code(&KeyCodeInput::Numeric(23)).unwrap(), 23);
        assert_eq!(resolve_key_code(&KeyCodeInput::Numeric(400)).unwrap(), 400);

        assert!(resolve_key_code(&KeyCodeInput::Numeric(0)).is_err());
        assert!(resolve_key_code(&KeyCodeInput::Numeric(401)).is_err());
        assert!(resolve_key_code(&KeyCodeInput::Named("".into())).is_err());
        assert!(resolve_key_code(&KeyCodeInput::Named("NONEXISTENT".into())).is_err());
        assert!(resolve_key_code(&KeyCodeInput::Named("HOME; reboot".into())).is_err());
    }

    #[test]
    fn deserializes_untagged_number_or_string() {
        let num: KeyCodeInput = serde_json::from_str("23").unwrap();
        assert_eq!(num, KeyCodeInput::Numeric(23));

        let named: KeyCodeInput = serde_json::from_str("\"HOME\"").unwrap();
        assert_eq!(named, KeyCodeInput::Named("HOME".into()));
    }
}
