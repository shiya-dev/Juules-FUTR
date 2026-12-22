//! FUTR's platform-neutral scene model and validated JSON codec.
//!
//! This crate deliberately contains no game, windowing, GPU, or Java dependencies.
//! Adapters capture source operations and translate only supported operations into
//! this versioned representation. Unsupported source behavior must be reported by
//! the adapter rather than silently approximated.

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SCENE_FORMAT_VERSION: u32 = 1;
pub const MAX_SCENE_DIMENSION: u32 = 16_384;
pub const MAX_COMMANDS: usize = 100_000;
pub const MAX_TEXT_BYTES: usize = 1_000_000;
pub const MAX_ASSET_ID_BYTES: usize = 256;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub format_version: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub commands: Vec<DrawCommand>,
}

impl Scene {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            format_version: SCENE_FORMAT_VERSION,
            width,
            height,
            commands: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.format_version != SCENE_FORMAT_VERSION {
            return Err(ValidationError::UnsupportedVersion(self.format_version));
        }
        if self.width == 0 || self.height == 0
            || self.width > MAX_SCENE_DIMENSION
            || self.height > MAX_SCENE_DIMENSION
        {
            return Err(ValidationError::InvalidDimensions {
                width: self.width,
                height: self.height,
            });
        }
        if self.commands.len() > MAX_COMMANDS {
            return Err(ValidationError::TooManyCommands(self.commands.len()));
        }

        for (index, command) in self.commands.iter().enumerate() {
            command.validate().map_err(|source| ValidationError::Command {
                index,
                source: Box::new(source),
            })?;
        }
        Ok(())
    }

    pub fn from_json(input: &str) -> Result<Self, SceneError> {
        let scene: Self = serde_json::from_str(input)?;
        scene.validate()?;
        Ok(scene)
    }

    pub fn to_json(&self) -> Result<String, SceneError> {
        self.validate()?;
        Ok(serde_json::to_string(self)?)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DrawCommand {
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: Color,
    },
    Texture {
        asset: String,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        color: Color,
        #[serde(default = "default_font_size")]
        font_size: f32,
    },
}

impl DrawCommand {
    fn validate(&self) -> Result<(), CommandValidationError> {
        match self {
            Self::Rect { x, y, width, height, color: _ } => {
                finite("x", *x)?;
                finite("y", *y)?;
                finite("width", *width)?;
                finite("height", *height)?;
                if *width <= 0.0 || *height <= 0.0 {
                    return Err(CommandValidationError::NonPositiveExtent);
                }
                Ok(())
            }
            Self::Texture { asset, x, y, width, height } => {
                finite("x", *x)?;
                finite("y", *y)?;
                finite("width", *width)?;
                finite("height", *height)?;
                if *width <= 0.0 || *height <= 0.0 {
                    return Err(CommandValidationError::NonPositiveExtent);
                }
                if asset.trim().is_empty() {
                    return Err(CommandValidationError::BlankAssetId);
                }
                if asset.len() > MAX_ASSET_ID_BYTES {
                    return Err(CommandValidationError::AssetIdTooLarge(asset.len()));
                }
                Ok(())
            }
            Self::Text { x, y, text, color: _, font_size } => {
                finite("x", *x)?;
                finite("y", *y)?;
                finite("font_size", *font_size)?;
                if *font_size <= 0.0 {
                    return Err(CommandValidationError::NonPositiveFontSize);
                }
                if text.len() > MAX_TEXT_BYTES {
                    return Err(CommandValidationError::TextTooLarge(text.len()));
                }
                Ok(())
            }
        }
    }
}

fn default_font_size() -> f32 { 16.0 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    #[serde(default = "opaque")]
    pub a: u8,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

const fn opaque() -> u8 { 255 }

fn finite(field: &'static str, value: f32) -> Result<(), CommandValidationError> {
    if value.is_finite() { Ok(()) } else {
        Err(CommandValidationError::NonFiniteNumber { field })
    }
}

#[derive(Debug, Error)]
pub enum SceneError {
    #[error("invalid scene JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("scene validation failed: {0}")]
    Validation(#[from] ValidationError),
}

#[derive(Debug, Error)]
pub enum ValidationError {
    #[error("unsupported scene format version {0}")]
    UnsupportedVersion(u32),
    #[error("invalid scene dimensions {width}x{height}; each must be 1..={MAX_SCENE_DIMENSION}")]
    InvalidDimensions { width: u32, height: u32 },
    #[error("scene contains {0} commands; maximum is {MAX_COMMANDS}")]
    TooManyCommands(usize),
    #[error("command {index} is invalid: {source}")]
    Command { index: usize, source: Box<CommandValidationError> },
}

#[derive(Debug, Error)]
pub enum CommandValidationError {
    #[error("{field} must be a finite number")]
    NonFiniteNumber { field: &'static str },
    #[error("rectangle width and height must be positive")]
    NonPositiveExtent,
    #[error("font size must be positive")]
    NonPositiveFontSize,
    #[error("text is {0} bytes; maximum is {MAX_TEXT_BYTES}")]
    TextTooLarge(usize),
    #[error("texture asset identifier cannot be blank")]
    BlankAssetId,
    #[error("texture asset identifier is {0} bytes; maximum is {MAX_ASSET_ID_BYTES}")]
    AssetIdTooLarge(usize),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_json_round_trip_preserves_commands() {
        let mut scene = Scene::new(320, 180);
        scene.commands.push(DrawCommand::Rect {
            x: 2.0, y: 3.0, width: 40.0, height: 20.0,
            color: Color::rgba(10, 20, 30, 255),
        });
        scene.commands.push(DrawCommand::Text {
            x: 8.0, y: 12.0, text: "FUTR".into(),
            color: Color::rgba(255, 255, 255, 255), font_size: 14.0,
        });

        let encoded = scene.to_json().expect("valid scene encodes");
        let decoded = Scene::from_json(&encoded).expect("encoded scene decodes");
        assert_eq!(decoded, scene);
    }

    #[test]
    fn rejects_unknown_format_versions() {
        let json = r#"{"format_version":99,"width":10,"height":10,"commands":[]}"#;
        assert!(matches!(
            Scene::from_json(json),
            Err(SceneError::Validation(ValidationError::UnsupportedVersion(99)))
        ));
    }

    #[test]
    fn rejects_non_finite_geometry() {
        let mut scene = Scene::new(10, 10);
        scene.commands.push(DrawCommand::Rect {
            x: f32::NAN, y: 0.0, width: 1.0, height: 1.0,
            color: Color::rgba(0, 0, 0, 255),
        });
        assert!(matches!(
            scene.validate(),
            Err(ValidationError::Command { index: 0, .. })
        ));
    }


    #[test]
    fn validates_texture_asset_commands() {
        let mut scene = Scene::new(8, 8);
        scene.commands.push(DrawCommand::Texture {
            asset: "ui/logo".into(), x: 0.0, y: 0.0, width: 4.0, height: 4.0,
        });
        assert!(scene.validate().is_ok());
        scene.commands[0] = DrawCommand::Texture {
            asset: " ".into(), x: 0.0, y: 0.0, width: 4.0, height: 4.0,
        };
        assert!(matches!(
            scene.validate(),
            Err(ValidationError::Command { source, .. })
                if matches!(**source, CommandValidationError::BlankAssetId)
        ));
    }

    #[test]
    fn rejects_zero_sized_scenes() {
        assert!(matches!(
            Scene::new(0, 10).validate(),
            Err(ValidationError::InvalidDimensions { .. })
        ));
    }
}
