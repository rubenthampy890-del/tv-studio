pub mod scrcpy;
pub mod screencap_fallback;
pub mod session;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::adb::AdbError;

pub use session::{PreviewFrameCallback, PreviewManager, PreviewStateCallback};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewMode {
    Scrcpy,
    ScreencapFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewStateKind {
    Starting,
    Streaming,
    Fallback,
    DrmBlocked,
    Stopped,
    Error,
}

pub const BINARY_FRAME_HEADER_LEN: usize = 18;
pub const FRAME_FLAG_KEYFRAME: u8 = 1 << 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewFrameFormat {
    H264,
    Png,
}

impl PreviewFrameFormat {
    pub fn as_wire_byte(self) -> u8 {
        match self {
            PreviewFrameFormat::H264 => 0,
            PreviewFrameFormat::Png => 1,
        }
    }

    pub fn from_wire_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(PreviewFrameFormat::H264),
            1 => Some(PreviewFrameFormat::Png),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartPreviewRequest {
    pub serial: Option<String>,
    pub mode: Option<PreviewMode>,
    pub max_size: Option<u32>,
    pub max_fps: Option<u32>,
    pub bit_rate: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartPreviewResult {
    pub session_id: String,
    pub active_mode: PreviewMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewStateEvent {
    pub session_id: String,
    pub state: PreviewStateKind,
    pub fps: Option<f32>,
    pub message: Option<String>,
}

/// Binary preview frame packet (zero base64 / zero JSON escaping overhead).
///
/// Wire layout (18-byte little-endian header + raw H.264/PNG payload):
/// - byte `0`      : `format: u8` (`0 = h264`, `1 = png`)
/// - byte `1`      : `flags: u8` (`bit0 = keyframe`)
/// - bytes `2..6`  : `width: u32` (LE)
/// - bytes `6..10` : `height: u32` (LE)
/// - bytes `10..18`: `sequence: u64` (LE)
/// - bytes `18..`  : raw payload bytes (H.264 Annex-B packet or PNG image)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFramePacket {
    pub format: PreviewFrameFormat,
    pub width: u32,
    pub height: u32,
    pub sequence: u64,
    pub is_keyframe: bool,
    pub payload: Vec<u8>,
}

impl PreviewFramePacket {
    /// Packs the 18-byte LE header + raw payload into a single contiguous buffer
    /// suitable for Tauri v2 `Channel<InvokeResponseBody>` (`InvokeResponseBody::Raw`).
    pub fn encode_binary_frame(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(BINARY_FRAME_HEADER_LEN + self.payload.len());
        out.push(self.format.as_wire_byte());
        out.push(if self.is_keyframe {
            FRAME_FLAG_KEYFRAME
        } else {
            0
        });
        out.extend_from_slice(&self.width.to_le_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
        out.extend_from_slice(&self.sequence.to_le_bytes());
        out.extend_from_slice(&self.payload);
        out
    }

    /// Encodes into a pre-allocated buffer (reused across frames on hot paths).
    pub fn encode_binary_frame_into(&self, out: &mut Vec<u8>) {
        out.clear();
        out.reserve(BINARY_FRAME_HEADER_LEN + self.payload.len());
        out.push(self.format.as_wire_byte());
        out.push(if self.is_keyframe {
            FRAME_FLAG_KEYFRAME
        } else {
            0
        });
        out.extend_from_slice(&self.width.to_le_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
        out.extend_from_slice(&self.sequence.to_le_bytes());
        out.extend_from_slice(&self.payload);
    }

    /// Decodes a packed binary frame (used in round-trip unit tests and tooling).
    pub fn decode_binary_frame(bytes: &[u8]) -> Result<Self, PreviewError> {
        if bytes.len() < BINARY_FRAME_HEADER_LEN {
            return Err(PreviewError::Protocol(format!(
                "Binary preview frame truncated: expected at least {BINARY_FRAME_HEADER_LEN} bytes, got {}",
                bytes.len()
            )));
        }
        let format = PreviewFrameFormat::from_wire_byte(bytes[0]).ok_or_else(|| {
            PreviewError::Protocol(format!(
                "Unknown binary preview frame format byte: {}",
                bytes[0]
            ))
        })?;
        let is_keyframe = (bytes[1] & FRAME_FLAG_KEYFRAME) != 0;
        let width = u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]);
        let height = u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]);
        let sequence = u64::from_le_bytes([
            bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17],
        ]);
        let payload = bytes[BINARY_FRAME_HEADER_LEN..].to_vec();
        Ok(Self {
            format,
            width,
            height,
            sequence,
            is_keyframe,
            payload,
        })
    }
}

/// Packs header fields and a borrowed payload slice directly into a fresh binary frame buffer.
pub fn pack_binary_frame(
    format: PreviewFrameFormat,
    width: u32,
    height: u32,
    sequence: u64,
    is_keyframe: bool,
    payload: &[u8],
) -> Result<Vec<u8>, PreviewError> {
    let total = BINARY_FRAME_HEADER_LEN
        .checked_add(payload.len())
        .ok_or_else(|| PreviewError::Protocol("Binary frame size overflow.".to_string()))?;
    let mut out = Vec::with_capacity(total);
    out.push(format.as_wire_byte());
    out.push(if is_keyframe { FRAME_FLAG_KEYFRAME } else { 0 });
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&sequence.to_le_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

#[derive(Debug, Clone, Error)]
pub enum PreviewError {
    #[error(transparent)]
    Adb(#[from] AdbError),

    #[error("{0}")]
    InvalidInput(String),

    #[error("scrcpy-server.jar not found: {0}")]
    ServerNotFound(String),

    #[error("scrcpy startup failed: {0}")]
    ScrcpyFailed(String),

    #[error("Preview protocol error: {0}")]
    Protocol(String),

    #[error("Preview I/O error: {0}")]
    Io(String),

    #[error("Screencap fallback failed: {0}")]
    ScreencapFailed(String),
}

impl PreviewError {
    /// Returns the exact `SCREAMING_SNAKE_CASE` error code defined in `docs/IPC_CONTRACT.md`.
    pub fn error_code_str(&self) -> &'static str {
        match self {
            PreviewError::Adb(err) => err.error_code_str(),
            PreviewError::InvalidInput(_) => "INVALID_INPUT",
            PreviewError::ServerNotFound(_)
            | PreviewError::ScrcpyFailed(_)
            | PreviewError::Protocol(_)
            | PreviewError::Io(_)
            | PreviewError::ScreencapFailed(_) => "ADB_COMMAND_FAILED",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        match self {
            PreviewError::Adb(err) => err.is_recoverable(),
            _ => true,
        }
    }

    pub fn detail(&self) -> Option<String> {
        match self {
            PreviewError::Adb(err) => err.detail(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_dtos_with_contract_casing() {
        let req = StartPreviewRequest {
            serial: Some("192.168.1.50:5555".into()),
            mode: Some(PreviewMode::ScreencapFallback),
            max_size: Some(1280),
            max_fps: Some(30),
            bit_rate: Some(4_000_000),
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["mode"], "screencap_fallback");
        assert_eq!(json["maxSize"], 1280);
        assert_eq!(json["maxFps"], 30);
        assert_eq!(json["bitRate"], 4_000_000);

        let res = StartPreviewResult {
            session_id: "sess-1".into(),
            active_mode: PreviewMode::Scrcpy,
        };
        let res_json = serde_json::to_value(&res).unwrap();
        assert_eq!(res_json["sessionId"], "sess-1");
        assert_eq!(res_json["activeMode"], "scrcpy");

        let state = PreviewStateEvent {
            session_id: "sess-1".into(),
            state: PreviewStateKind::DrmBlocked,
            fps: Some(2.0),
            message: Some("DRM content".into()),
        };
        let state_json = serde_json::to_value(&state).unwrap();
        assert_eq!(state_json["sessionId"], "sess-1");
        assert_eq!(state_json["state"], "drm_blocked");
    }

    #[test]
    fn round_trips_packed_binary_frame_header_and_payload() {
        let packet = PreviewFramePacket {
            format: PreviewFrameFormat::H264,
            width: 1280,
            height: 720,
            sequence: 0x0102_0304_0506_0708,
            is_keyframe: true,
            payload: vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88],
        };
        let encoded = packet.encode_binary_frame();
        assert_eq!(encoded.len(), BINARY_FRAME_HEADER_LEN + 6);
        assert_eq!(encoded[0], 0);
        assert_eq!(encoded[1], FRAME_FLAG_KEYFRAME);
        assert_eq!(&encoded[2..6], &1280u32.to_le_bytes());
        assert_eq!(&encoded[6..10], &720u32.to_le_bytes());
        assert_eq!(&encoded[10..18], &0x0102_0304_0506_0708u64.to_le_bytes());

        let decoded = PreviewFramePacket::decode_binary_frame(&encoded).unwrap();
        assert_eq!(decoded, packet);

        let png_bytes =
            pack_binary_frame(PreviewFrameFormat::Png, 1920, 1080, 42, false, b"\x89PNG").unwrap();
        assert_eq!(png_bytes[0], 1);
        assert_eq!(png_bytes[1], 0);
        let decoded_png = PreviewFramePacket::decode_binary_frame(&png_bytes).unwrap();
        assert_eq!(decoded_png.format, PreviewFrameFormat::Png);
        assert!(!decoded_png.is_keyframe);
        assert_eq!(decoded_png.payload, b"\x89PNG");
    }

    #[test]
    fn rejects_invalid_binary_frame() {
        assert!(PreviewFramePacket::decode_binary_frame(&[0u8; 10]).is_err());
        let mut bad_fmt = [0u8; BINARY_FRAME_HEADER_LEN];
        bad_fmt[0] = 99;
        assert!(PreviewFramePacket::decode_binary_frame(&bad_fmt).is_err());
    }

    #[test]
    fn error_codes_match_contract() {
        assert_eq!(
            PreviewError::InvalidInput("bad".into()).error_code_str(),
            "INVALID_INPUT"
        );
        assert_eq!(
            PreviewError::ServerNotFound("missing".into()).error_code_str(),
            "ADB_COMMAND_FAILED"
        );
        assert_eq!(
            PreviewError::Adb(AdbError::DeviceOffline("offline".into())).error_code_str(),
            "DEVICE_OFFLINE"
        );
    }
}
