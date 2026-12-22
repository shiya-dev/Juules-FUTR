//! Embeddable FUTR bridge endpoint for application and server runtimes.
//!
//! The host owns its transport and connection security. This crate handles the
//! negotiated protocol messages and delegates supported scenes to futr-render.

use futr_bridge::{
    BridgeError, BridgeMessage, BridgeOperation, BridgeResult, Hello, HelloAccepted,
    PeerInfo, decode_frame, encode_frame,
};
use futr_core::Color;
use futr_render::{RenderError, render_scene};
use thiserror::Error;

pub const HOST_CAPABILITIES: &[&str] = &["render.png", "render.rect", "scene.v1"];

#[derive(Debug, Error)]
pub enum HostError {
    #[error("invalid local host configuration: {0}")]
    InvalidConfiguration(String),
    #[error("peer must complete bridge negotiation before sending requests")]
    HandshakeRequired,
    #[error("received a message that this server endpoint cannot handle")]
    UnexpectedMessage,
    #[error(transparent)]
    Bridge(#[from] BridgeError),
}

/// A per-connection message handler. It tracks handshake completion; transport,
/// peer authentication, and authorization remain owned by the embedding host.
pub struct FutrHost {
    local_hello: Hello,
    negotiated: bool,
    negotiated_max_frame_bytes: u32,
}

impl FutrHost {
    pub fn new(peer: PeerInfo, max_frame_bytes: u32) -> Result<Self, HostError> {
        let hello = Hello {
            peer,
            protocol_versions: vec![futr_bridge::BRIDGE_PROTOCOL_VERSION],
            scene_versions: vec![futr_core::SCENE_FORMAT_VERSION],
            capabilities: HOST_CAPABILITIES.iter().map(|value| (*value).to_owned()).collect(),
            max_frame_bytes,
        };
        hello.validate()?;
        Ok(Self { local_hello: hello, negotiated: false, negotiated_max_frame_bytes: max_frame_bytes })
    }

    pub fn local_hello(&self) -> &Hello {
        &self.local_hello
    }

    /// Process one validated protocol message. A Hello is answered with negotiated
    /// versions; requests are answered with a correlated response.
    pub fn handle(&mut self, message: BridgeMessage) -> Result<BridgeMessage, HostError> {
        message.validate()?;
        match message {
            BridgeMessage::Hello(remote) => {
                if self.negotiated {
                    return Err(HostError::UnexpectedMessage);
                }
                let accepted: HelloAccepted = self.local_hello.negotiate(&remote)?;
                self.negotiated_max_frame_bytes = accepted.max_frame_bytes;
                self.negotiated = true;
                Ok(BridgeMessage::HelloAccepted(accepted))
            }
            BridgeMessage::Request { request_id, operation } => {
                if !self.negotiated {
                    return Err(HostError::HandshakeRequired);
                }
                let result = match operation {
                    BridgeOperation::Ping => BridgeResult::Pong,
                    BridgeOperation::GetCapabilities => BridgeResult::Capabilities {
                        capabilities: self.local_hello.capabilities.clone(),
                    },
                    BridgeOperation::RenderScene { scene } => {
                        match render_scene(&scene, Color::rgba(0, 0, 0, 0))
                            .and_then(|image| {
                                let width = image.width();
                                let height = image.height();
                                let data = image.encode_png()?;
                                Ok((width, height, data))
                            }) {
                            Ok((width, height, data)) => BridgeResult::Rendered {
                                width,
                                height,
                                mime_type: "image/png".into(),
                                data,
                            },
                            Err(error) => render_failure(error),
                        }
                    }
                };
                Ok(BridgeMessage::Response { request_id, result })
            }
            BridgeMessage::HelloAccepted(_) | BridgeMessage::Response { .. } => {
                Err(HostError::UnexpectedMessage)
            }
        }
    }

    /// Decode one complete wire frame, handle it, and encode the response frame.
    /// This is suitable for TCP, named pipes, Unix sockets, or any host-owned
    /// reliable byte-stream transport.
    pub fn handle_frame(&mut self, frame: &[u8]) -> Result<Vec<u8>, HostError> {
        if frame.len() < 4 {
            return Err(BridgeError::InvalidFrameLength.into());
        }
        let incoming_size = u32::from_be_bytes(frame[..4].try_into().expect("four-byte prefix"));
        if incoming_size > self.negotiated_max_frame_bytes {
            return Err(BridgeError::InvalidFrameSize(incoming_size as usize).into());
        }
        let request = decode_frame(frame)?;
        let response = self.handle(request)?;
        let encoded = encode_frame(&response)?;
        if encoded.len().saturating_sub(4) > self.negotiated_max_frame_bytes as usize {
            return Err(BridgeError::InvalidFrameSize(encoded.len() - 4).into());
        }
        Ok(encoded)
    }
}

fn render_failure(error: RenderError) -> BridgeResult {
    let code = match &error {
        RenderError::UnsupportedCommand { .. } => "unsupported_operation",
        RenderError::InvalidScene(_) => "invalid_scene",
        RenderError::InvalidImageDimensions { .. } | RenderError::ImageTooLarge
        | RenderError::InvalidTextureGeometry => "invalid_render_size",
        RenderError::MissingTexture { .. } => "missing_texture",
        RenderError::TextureStore(_) => "texture_store_failed",
        RenderError::Png(_) => "render_encoding_failed",
    };
    BridgeResult::Failure {
        code: code.into(),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futr_bridge::{BridgeOperation, BridgeResult, decode_frame, encode_frame};
    use futr_core::{DrawCommand, Scene};

    fn host() -> FutrHost {
        FutrHost::new(
            PeerInfo {
                id: "futr-host".into(),
                name: "FUTR host".into(),
                version: "0.1.0".into(),
                runtime: "rust".into(),
            },
            1024 * 1024,
        ).unwrap()
    }

    fn negotiate(host: &mut FutrHost) {
        host.handle(BridgeMessage::Hello(Hello {
            peer: PeerInfo { id: "client".into(), name: "client".into(), version: "1".into(), runtime: "test".into() },
            protocol_versions: vec![1],
            scene_versions: vec![1],
            capabilities: vec!["render.png".into()],
            max_frame_bytes: 1024 * 1024,
        })).unwrap();
    }

    #[test]
    fn negotiates_with_futrrust_peer() {
        let remote = Hello {
            peer: PeerInfo {
                id: "futrrust".into(),
                name: "Juules-FUTRRust".into(),
                version: "0.1.0".into(),
                runtime: "rust".into(),
            },
            protocol_versions: vec![1],
            scene_versions: vec![1],
            capabilities: vec!["render.png".into(), "world.events".into()],
            max_frame_bytes: 512 * 1024,
        };
        let accepted = host().handle(BridgeMessage::Hello(remote)).unwrap();
        let BridgeMessage::HelloAccepted(accepted) = accepted else {
            panic!("expected negotiated hello response");
        };
        assert_eq!(accepted.protocol_version, 1);
        assert_eq!(accepted.scene_version, 1);
        assert_eq!(accepted.capabilities, vec!["render.png"]);
        assert_eq!(accepted.max_frame_bytes, 512 * 1024);
    }

    #[test]
    fn rejects_requests_before_handshake() {
        let mut host = host();
        let result = host.handle(BridgeMessage::Request {
            request_id: 1,
            operation: BridgeOperation::Ping,
        });
        assert!(matches!(result, Err(HostError::HandshakeRequired)));
    }

    #[test]
    fn handles_ping_request() {
        let mut host = host();
        negotiate(&mut host);
        let response = host.handle(BridgeMessage::Request {
            request_id: 4,
            operation: BridgeOperation::Ping,
        }).unwrap();
        assert!(matches!(response, BridgeMessage::Response {
            request_id: 4,
            result: BridgeResult::Pong,
        }));
    }

    #[test]
    fn enforces_negotiated_frame_limit() {
        let mut host = host();
        host.handle(BridgeMessage::Hello(Hello {
            peer: PeerInfo { id: "client".into(), name: "client".into(), version: "1".into(), runtime: "test".into() },
            protocol_versions: vec![1],
            scene_versions: vec![1],
            capabilities: vec!["render.png".into()],
            max_frame_bytes: 512,
        })).unwrap();

        let mut scene = Scene::new(1, 1);
        scene.commands.push(DrawCommand::Text {
            x: 0.0, y: 0.0, text: "x".repeat(700),
            color: Color::rgba(255, 255, 255, 255), font_size: 12.0,
        });
        let request = BridgeMessage::Request {
            request_id: 14,
            operation: BridgeOperation::RenderScene { scene },
        };
        let frame = encode_frame(&request).unwrap();
        assert!(matches!(host.handle_frame(&frame), Err(HostError::Bridge(BridgeError::InvalidFrameSize(_)))));
    }

    #[test]
    fn renders_a_scene_to_png_over_the_wire_protocol() {
        let mut scene = Scene::new(2, 2);
        scene.commands.push(DrawCommand::Rect {
            x: 0.0, y: 0.0, width: 2.0, height: 2.0,
            color: Color::rgba(20, 40, 60, 255),
        });
        let request = BridgeMessage::Request {
            request_id: 12,
            operation: BridgeOperation::RenderScene { scene },
        };
        let mut host = host();
        negotiate(&mut host);
        let response_frame = host.handle_frame(&encode_frame(&request).unwrap()).unwrap();
        let response = decode_frame(&response_frame).unwrap();
        let BridgeMessage::Response { request_id, result: BridgeResult::Rendered {
            width, height, mime_type, data,
        }} = response else {
            panic!("expected rendered response");
        };
        assert_eq!(request_id, 12);
        assert_eq!((width, height), (2, 2));
        assert_eq!(mime_type, "image/png");
        assert_eq!(&data[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn reports_missing_texture_as_a_protocol_failure() {
        let mut scene = Scene::new(1, 1);
        scene.commands.push(DrawCommand::Texture {
            asset: "not-installed".into(), x: 0.0, y: 0.0, width: 1.0, height: 1.0,
        });
        let mut host = host();
        negotiate(&mut host);
        let response = host.handle(BridgeMessage::Request {
            request_id: 15,
            operation: BridgeOperation::RenderScene { scene },
        }).unwrap();
        assert!(matches!(response, BridgeMessage::Response {
            request_id: 15,
            result: BridgeResult::Failure { code, .. },
        } if code == "missing_texture"));
    }

    #[test]
    fn reports_text_as_unsupported_instead_of_faking_output() {
        let mut scene = Scene::new(8, 8);
        scene.commands.push(DrawCommand::Text {
            x: 0.0, y: 0.0, text: "hello".into(),
            color: Color::rgba(255, 255, 255, 255), font_size: 12.0,
        });
        let mut host = host();
        negotiate(&mut host);
        let response = host.handle(BridgeMessage::Request {
            request_id: 13,
            operation: BridgeOperation::RenderScene { scene },
        }).unwrap();
        assert!(matches!(response, BridgeMessage::Response {
            request_id: 13,
            result: BridgeResult::Failure { code, .. },
        } if code == "unsupported_operation"));
    }
}
