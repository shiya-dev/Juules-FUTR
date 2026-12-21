//! Versioned, transport-neutral FUTR interoperability protocol.
//!
//! Hosts may carry frames over any reliable byte stream. This crate deliberately
//! does not open sockets or provide authentication, encryption, or sandboxing.

use std::io::{Read, Write};

use futr_core::Scene;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const BRIDGE_PROTOCOL_VERSION: u16 = 1;
pub const MAX_FRAME_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_CAPABILITIES: usize = 256;
pub const MAX_CAPABILITY_ID_BYTES: usize = 128;
pub const MAX_PEER_FIELD_BYTES: usize = 128;
pub const MAX_RESPONSE_BYTES: usize = 24 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeerInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub runtime: String,
}

impl PeerInfo {
    pub fn validate(&self) -> Result<(), BridgeError> {
        validate_identifier("peer id", &self.id)?;
        validate_text("peer name", &self.name, MAX_PEER_FIELD_BYTES)?;
        validate_text("peer version", &self.version, MAX_PEER_FIELD_BYTES)?;
        validate_identifier("runtime", &self.runtime)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    pub peer: PeerInfo,
    pub protocol_versions: Vec<u16>,
    pub scene_versions: Vec<u32>,
    pub capabilities: Vec<String>,
    pub max_frame_bytes: u32,
}

impl Hello {
    pub fn validate(&self) -> Result<(), BridgeError> {
        self.peer.validate()?;
        if self.protocol_versions.is_empty()
            || self.protocol_versions.len() > 16
            || self.protocol_versions.contains(&0)
            || has_duplicates(&self.protocol_versions)
        {
            return Err(BridgeError::InvalidVersionList("protocol"));
        }
        if self.scene_versions.is_empty()
            || self.scene_versions.len() > 16
            || self.scene_versions.contains(&0)
            || has_duplicates(&self.scene_versions)
        {
            return Err(BridgeError::InvalidVersionList("scene"));
        }
        if self.max_frame_bytes == 0 || self.max_frame_bytes as usize > MAX_FRAME_BYTES {
            return Err(BridgeError::InvalidFrameLimit(self.max_frame_bytes));
        }
        validate_capabilities(&self.capabilities)
    }

    /// Select the highest common protocol and scene versions, and only capabilities
    /// both peers explicitly advertise.
    pub fn negotiate(&self, remote: &Hello) -> Result<HelloAccepted, BridgeError> {
        self.validate()?;
        remote.validate()?;
        let protocol_version = highest_common(&self.protocol_versions, &remote.protocol_versions)
            .ok_or(BridgeError::NoCommonProtocol)?;
        let scene_version = highest_common(&self.scene_versions, &remote.scene_versions)
            .ok_or(BridgeError::NoCommonSceneVersion)?;
        let mut capabilities = self.capabilities.iter()
            .filter(|item| remote.capabilities.contains(item))
            .cloned()
            .collect::<Vec<_>>();
        capabilities.sort();
        let accepted = HelloAccepted {
            peer: self.peer.clone(),
            protocol_version,
            scene_version,
            capabilities,
            max_frame_bytes: self.max_frame_bytes.min(remote.max_frame_bytes),
        };
        accepted.validate()?;
        Ok(accepted)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelloAccepted {
    pub peer: PeerInfo,
    pub protocol_version: u16,
    pub scene_version: u32,
    pub capabilities: Vec<String>,
    pub max_frame_bytes: u32,
}

impl HelloAccepted {
    pub fn validate(&self) -> Result<(), BridgeError> {
        self.peer.validate()?;
        if self.protocol_version == 0 || self.scene_version == 0 {
            return Err(BridgeError::InvalidNegotiatedVersion);
        }
        if self.max_frame_bytes == 0 || self.max_frame_bytes as usize > MAX_FRAME_BYTES {
            return Err(BridgeError::InvalidFrameLimit(self.max_frame_bytes));
        }
        validate_capabilities(&self.capabilities)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeMessage {
    Hello(Hello),
    HelloAccepted(HelloAccepted),
    Request {
        request_id: u64,
        operation: BridgeOperation,
    },
    Response {
        request_id: u64,
        result: BridgeResult,
    },
}

impl BridgeMessage {
    pub fn validate(&self) -> Result<(), BridgeError> {
        match self {
            Self::Hello(hello) => hello.validate(),
            Self::HelloAccepted(accepted) => accepted.validate(),
            Self::Request { request_id, operation } => {
                validate_request_id(*request_id)?;
                if let BridgeOperation::RenderScene { scene } = operation {
                    scene.validate().map_err(|error| BridgeError::InvalidScene(error.to_string()))?;
                }
                Ok(())
            }
            Self::Response { request_id, result } => {
                validate_request_id(*request_id)?;
                if let BridgeResult::Rendered { width, height, mime_type, data } = result {
                    if *width == 0 || *height == 0 {
                        return Err(BridgeError::InvalidRenderedDimensions);
                    }
                    validate_text("MIME type", mime_type, 128)?;
                    if data.is_empty() || data.len() > MAX_RESPONSE_BYTES {
                        return Err(BridgeError::InvalidResponseSize(data.len()));
                    }
                }
                if let BridgeResult::Capabilities { capabilities } = result {
                    validate_capabilities(capabilities)?;
                }
                if let BridgeResult::Failure { code, message } = result {
                    validate_identifier("error code", code)?;
                    validate_text("error message", message, 1024)?;
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum BridgeOperation {
    Ping,
    GetCapabilities,
    RenderScene { scene: Scene },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum BridgeResult {
    Pong,
    Capabilities { capabilities: Vec<String> },
    Rendered {
        width: u32,
        height: u32,
        mime_type: String,
        data: Vec<u8>,
    },
    Failure { code: String, message: String },
}

#[derive(Debug, Error)]
pub enum BridgeError {
    #[error("invalid {0}: expected a bounded lowercase identifier")]
    InvalidIdentifier(&'static str),
    #[error("invalid {0}: value is blank or exceeds its byte limit")]
    InvalidText(&'static str),
    #[error("invalid {0} version list")]
    InvalidVersionList(&'static str),
    #[error("invalid frame size limit {0}")]
    InvalidFrameLimit(u32),
    #[error("peers have no common bridge protocol version")]
    NoCommonProtocol,
    #[error("peers have no common scene format version")]
    NoCommonSceneVersion,
    #[error("negotiated versions must be non-zero")]
    InvalidNegotiatedVersion,
    #[error("invalid request ID: zero is reserved")]
    InvalidRequestId,
    #[error("invalid capabilities: too many entries or duplicate/invalid ID")]
    InvalidCapabilities,
    #[error("scene validation failed: {0}")]
    InvalidScene(String),
    #[error("rendered image dimensions must be non-zero")]
    InvalidRenderedDimensions,
    #[error("render response has unsupported data size {0}")]
    InvalidResponseSize(usize),
    #[error("frame length {0} is outside the supported range")]
    InvalidFrameSize(usize),
    #[error("frame is truncated or has trailing bytes")]
    InvalidFrameLength,
    #[error("invalid bridge JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

fn has_duplicates<T: Copy + Ord>(values: &[T]) -> bool {
    let mut sorted = values.to_vec();
    sorted.sort();
    sorted.windows(2).any(|pair| pair[0] == pair[1])
}

fn highest_common<T: Copy + Ord>(left: &[T], right: &[T]) -> Option<T> {
    left.iter().filter(|item| right.contains(item)).copied().max()
}

fn validate_request_id(id: u64) -> Result<(), BridgeError> {
    if id == 0 { Err(BridgeError::InvalidRequestId) } else { Ok(()) }
}

fn validate_identifier(field: &'static str, value: &str) -> Result<(), BridgeError> {
    if value.is_empty()
        || value.len() > MAX_CAPABILITY_ID_BYTES
        || !value.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
        || !value.as_bytes()[0].is_ascii_lowercase() && !value.as_bytes()[0].is_ascii_digit()
    {
        return Err(BridgeError::InvalidIdentifier(field));
    }
    Ok(())
}

fn validate_text(field: &'static str, value: &str, max: usize) -> Result<(), BridgeError> {
    if value.trim().is_empty() || value.len() > max {
        return Err(BridgeError::InvalidText(field));
    }
    Ok(())
}

fn validate_capabilities(values: &[String]) -> Result<(), BridgeError> {
    if values.len() > MAX_CAPABILITIES {
        return Err(BridgeError::InvalidCapabilities);
    }
    let mut sorted = values.to_vec();
    sorted.sort();
    sorted.dedup();
    if sorted.len() != values.len()
        || values.iter().any(|value| validate_identifier("capability", value).is_err())
    {
        return Err(BridgeError::InvalidCapabilities);
    }
    Ok(())
}

/// Serialize and prefix one message with a four-byte, big-endian payload length.
pub fn encode_frame(message: &BridgeMessage) -> Result<Vec<u8>, BridgeError> {
    message.validate()?;
    let payload = serde_json::to_vec(message)?;
    if payload.is_empty() || payload.len() > MAX_FRAME_BYTES {
        return Err(BridgeError::InvalidFrameSize(payload.len()));
    }
    let length = u32::try_from(payload.len()).map_err(|_| BridgeError::InvalidFrameSize(payload.len()))?;
    let mut frame = Vec::with_capacity(payload.len() + 4);
    frame.extend_from_slice(&length.to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

/// Decode exactly one length-prefixed frame; extra bytes are rejected.
pub fn decode_frame(frame: &[u8]) -> Result<BridgeMessage, BridgeError> {
    if frame.len() < 4 {
        return Err(BridgeError::InvalidFrameLength);
    }
    let length = u32::from_be_bytes(frame[..4].try_into().expect("four-byte prefix")) as usize;
    validate_frame_size(length)?;
    if frame.len() != length + 4 {
        return Err(BridgeError::InvalidFrameLength);
    }
    let message: BridgeMessage = serde_json::from_slice(&frame[4..])?;
    message.validate()?;
    Ok(message)
}

/// Read one frame from any reliable byte stream. read_exact handles fragmented
/// transport reads without assuming that a frame arrives in one packet.
pub fn read_frame<R: Read>(reader: &mut R) -> Result<BridgeMessage, BridgeError> {
    let mut prefix = [0u8; 4];
    reader.read_exact(&mut prefix)?;
    let length = u32::from_be_bytes(prefix) as usize;
    validate_frame_size(length)?;
    let mut payload = vec![0u8; length];
    reader.read_exact(&mut payload)?;
    let message: BridgeMessage = serde_json::from_slice(&payload)?;
    message.validate()?;
    Ok(message)
}

/// Write one complete frame to any reliable byte stream.
pub fn write_frame<W: Write>(writer: &mut W, message: &BridgeMessage) -> Result<(), BridgeError> {
    writer.write_all(&encode_frame(message)?)?;
    Ok(())
}

fn validate_frame_size(length: usize) -> Result<(), BridgeError> {
    if length == 0 || length > MAX_FRAME_BYTES {
        return Err(BridgeError::InvalidFrameSize(length));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn peer(id: &str) -> PeerInfo {
        PeerInfo { id: id.into(), name: id.into(), version: "0.1.0".into(), runtime: "rust".into() }
    }

    fn hello(id: &str, protocols: Vec<u16>, scenes: Vec<u32>, capabilities: Vec<&str>) -> Hello {
        Hello {
            peer: peer(id),
            protocol_versions: protocols,
            scene_versions: scenes,
            capabilities: capabilities.into_iter().map(str::to_owned).collect(),
            max_frame_bytes: 1024 * 1024,
        }
    }

    #[test]
    fn negotiates_highest_common_versions_and_capabilities() {
        let local = hello("futr", vec![1, 2], vec![1, 2], vec!["render.png", "scene.v1"]);
        let remote = hello("futrrust", vec![1, 2, 3], vec![1], vec!["render.png", "world.events"]);
        let accepted = local.negotiate(&remote).unwrap();
        assert_eq!(accepted.protocol_version, 2);
        assert_eq!(accepted.scene_version, 1);
        assert_eq!(accepted.capabilities, vec!["render.png"]);
    }

    #[test]
    fn rejects_incompatible_protocols() {
        let local = hello("futr", vec![1], vec![1], vec![]);
        let remote = hello("futrrust", vec![2], vec![1], vec![]);
        assert!(matches!(local.negotiate(&remote), Err(BridgeError::NoCommonProtocol)));
    }

    #[test]
    fn round_trips_a_ping_frame() {
        let message = BridgeMessage::Request { request_id: 7, operation: BridgeOperation::Ping };
        let frame = encode_frame(&message).unwrap();
        assert_eq!(decode_frame(&frame).unwrap(), message);
    }

    #[test]
    fn reads_and_writes_stream_frames() {
        let message = BridgeMessage::Response { request_id: 9, result: BridgeResult::Pong };
        let mut stream = Cursor::new(Vec::new());
        write_frame(&mut stream, &message).unwrap();
        stream.set_position(0);
        assert_eq!(read_frame(&mut stream).unwrap(), message);
    }

    #[test]
    fn rejects_zero_request_ids() {
        let message = BridgeMessage::Request { request_id: 0, operation: BridgeOperation::Ping };
        assert!(matches!(encode_frame(&message), Err(BridgeError::InvalidRequestId)));
    }

    #[test]
    fn rejects_oversized_frame_before_allocating_payload() {
        let mut frame = Cursor::new(((MAX_FRAME_BYTES as u32) + 1).to_be_bytes());
        assert!(matches!(read_frame(&mut frame), Err(BridgeError::InvalidFrameSize(_))));
    }

    #[test]
    fn accepts_language_neutral_interoperability_fixtures() {
        let hello: BridgeMessage = serde_json::from_str(include_str!("../../../examples/bridge/hello-futrrust.json")).unwrap();
        let request: BridgeMessage = serde_json::from_str(include_str!("../../../examples/bridge/ping-request.json")).unwrap();
        let response: BridgeMessage = serde_json::from_str(include_str!("../../../examples/bridge/ping-response.json")).unwrap();
        hello.validate().unwrap();
        request.validate().unwrap();
        response.validate().unwrap();
        assert!(matches!(hello, BridgeMessage::Hello(_)));
        assert!(matches!(request, BridgeMessage::Request { request_id: 1, operation: BridgeOperation::Ping }));
        assert!(matches!(response, BridgeMessage::Response { request_id: 1, result: BridgeResult::Pong }));
    }

    #[test]
    fn rejects_trailing_frame_bytes() {
        let message = BridgeMessage::Request { request_id: 1, operation: BridgeOperation::Ping };
        let mut frame = encode_frame(&message).unwrap();
        frame.push(0);
        assert!(matches!(decode_frame(&frame), Err(BridgeError::InvalidFrameLength)));
    }
}
