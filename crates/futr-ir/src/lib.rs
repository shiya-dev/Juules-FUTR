//! Legacy-compatible FUTR rendering intermediate representation.
//!
//! This crate preserves the original Java scene JSON contract while the Rust
//! implementation becomes authoritative. It is intentionally independent of
//! render backends and source runtimes.

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_DIMENSION: u32 = 4096;
pub const MAX_COMMANDS: usize = 100_000;
pub const MAX_TEXT_BYTES: usize = 1_000_000;
pub const MAX_ASSET_ID_BYTES: usize = 128;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub schema: u32,
    pub width: u32,
    pub height: u32,
    pub commands: Vec<RenderCommand>,
}

impl Scene {
    pub fn new(width: u32, height: u32) -> Self {
        Self { schema: SCHEMA_VERSION, width, height, commands: Vec::new() }
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.schema != SCHEMA_VERSION {
            return Err(ValidationError::UnsupportedSchema(self.schema));
        }
        if self.width == 0 || self.height == 0
            || self.width > MAX_DIMENSION || self.height > MAX_DIMENSION
        {
            return Err(ValidationError::InvalidDimensions { width: self.width, height: self.height });
        }
        if self.commands.len() > MAX_COMMANDS {
            return Err(ValidationError::TooManyCommands(self.commands.len()));
        }
        for (index, command) in self.commands.iter().enumerate() {
            command.validate().map_err(|source| ValidationError::Command {
                index, source: Box::new(source),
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
#[serde(tag = "op", rename_all = "camelCase")]
pub enum RenderCommand {
    Push,
    Pop,
    Translate { x: f64, y: f64 },
    Scale { x: f64, y: f64 },
    Rotate { degrees: f64 },
    Clip { x: f64, y: f64, width: f64, height: f64 },
    FillRect { x: f64, y: f64, width: f64, height: f64, argb: i32 },
    StrokeRect {
        x: f64, y: f64, width: f64, height: f64,
        #[serde(rename = "lineWidth")]
        line_width: f64,
        argb: i32,
    },
    RoundRect { x: f64, y: f64, width: f64, height: f64, radius: f64, argb: i32 },
    Text {
        text: String,
        x: f64,
        #[serde(rename = "baselineY")]
        baseline_y: f64,
        #[serde(default = "default_font")]
        font: String,
        size: f64,
        argb: i32,
    },
    Texture { asset: String, x: f64, y: f64, width: f64, height: f64 },
}

impl RenderCommand {
    fn validate(&self) -> Result<(), CommandError> {
        match self {
            Self::Push | Self::Pop => Ok(()),
            Self::Translate { x, y } => { finite("x", *x)?; finite("y", *y) }
            Self::Scale { x, y } => { finite("x", *x)?; finite("y", *y) }
            Self::Rotate { degrees } => finite("degrees", *degrees),
            Self::Clip { x, y, width, height }
            | Self::FillRect { x, y, width, height, .. } => {
                rect(*x, *y, *width, *height, false)
            }
            Self::Texture { asset, x, y, width, height } => {
                if asset.len() > MAX_ASSET_ID_BYTES {
                    return Err(CommandError::AssetIdTooLarge(asset.len()));
                }
                rect(*x, *y, *width, *height, false)
            }
            Self::StrokeRect { x, y, width, height, line_width, .. } => {
                rect(*x, *y, *width, *height, true)?;
                positive("line_width", *line_width)
            }
            Self::RoundRect { x, y, width, height, radius, .. } => {
                rect(*x, *y, *width, *height, true)?;
                if *radius < 0.0 { return Err(CommandError::Negative("radius")); }
                finite("radius", *radius)
            }
            Self::Text { text, x, baseline_y, font, size, .. } => {
                finite("x", *x)?;
                finite("baseline_y", *baseline_y)?;
                positive("size", *size)?;
                if text.len() > MAX_TEXT_BYTES { return Err(CommandError::TextTooLarge(text.len())); }
                if font.len() > 256 { return Err(CommandError::FontNameTooLarge); }
                Ok(())
            }
        }
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64, require_positive: bool) -> Result<(), CommandError> {
    finite("x", x)?;
    finite("y", y)?;
    finite("width", width)?;
    finite("height", height)?;
    if require_positive {
        positive("width", width)?;
        positive("height", height)?;
    }
    Ok(())
}
fn finite(name: &'static str, value: f64) -> Result<(), CommandError> {
    if value.is_finite() { Ok(()) } else { Err(CommandError::NonFinite(name)) }
}
fn positive(name: &'static str, value: f64) -> Result<(), CommandError> {
    finite(name, value)?;
    if value > 0.0 { Ok(()) } else { Err(CommandError::NonPositive(name)) }
}
fn default_font() -> String { "SansSerif".into() }

#[derive(Debug, Error)]
pub enum SceneError {
    #[error("invalid scene JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("scene validation failed: {0}")]
    Validation(#[from] ValidationError),
}

#[derive(Debug, Error)]
pub enum ValidationError {
    #[error("unsupported FUTR scene schema {0}")]
    UnsupportedSchema(u32),
    #[error("invalid scene dimensions {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },
    #[error("scene contains {0} commands; maximum is {MAX_COMMANDS}")]
    TooManyCommands(usize),
    #[error("command {index} is invalid: {source}")]
    Command { index: usize, source: Box<CommandError> },
}

#[derive(Debug, Error)]
pub enum CommandError {
    #[error("{0} must be finite")]
    NonFinite(&'static str),
    #[error("{0} must be positive")]
    NonPositive(&'static str),
    #[error("{0} cannot be negative")]
    Negative(&'static str),
    #[error("text is {0} bytes; maximum is {MAX_TEXT_BYTES}")]
    TextTooLarge(usize),
    #[error("font name exceeds 256 bytes")]
    FontNameTooLarge,
    #[error("asset identifier is {0} bytes; maximum is {MAX_ASSET_ID_BYTES}")]
    AssetIdTooLarge(usize),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_legacy_java_scene_contract() {
        let json = r#"{
            "schema":1,"width":320,"height":180,
            "commands":[
                {"op":"fillRect","x":1.0,"y":2.0,"width":30.0,"height":40.0,"argb":-1},
                {"op":"text","text":"FUTR","x":4.0,"baselineY":18.0,"font":"SansSerif","size":14.0,"argb":-1},
                {"op":"texture","asset":"logo","x":0.0,"y":0.0,"width":8.0,"height":8.0}
            ]
        }"#;
        let scene = Scene::from_json(json).unwrap();
        assert_eq!(scene.commands.len(), 3);
        let encoded = scene.to_json().unwrap();
        assert_eq!(Scene::from_json(&encoded).unwrap(), scene);
    }

    #[test]
    fn supports_optional_legacy_font_default() {
        let json = r#"{"schema":1,"width":1,"height":1,"commands":[{"op":"text","text":"x","x":0,"baselineY":1,"size":1,"argb":-1}]}"#;
        let scene = Scene::from_json(json).unwrap();
        assert!(matches!(&scene.commands[0], RenderCommand::Text { font, .. } if font == "SansSerif"));
    }

    #[test]
    fn rejects_invalid_scene_and_geometry() {
        let scene = Scene {
            schema: 1, width: 1, height: 1,
            commands: vec![RenderCommand::FillRect {
                x: f64::NAN, y: 0.0, width: 1.0, height: 1.0, argb: 0,
            }],
        };
        assert!(matches!(scene.validate(), Err(ValidationError::Command { index: 0, .. })));
    }

    #[test]
    fn preserves_legacy_camel_case_fields() {
        let command = RenderCommand::StrokeRect {
            x: 1.0, y: 2.0, width: 3.0, height: 4.0, line_width: 2.0, argb: -1,
        };
        let json = serde_json::to_string(&command).unwrap();
        assert!(json.contains("\"lineWidth\":2.0"));
        let text = RenderCommand::Text {
            text: "x".into(), x: 0.0, baseline_y: 1.0,
            font: "SansSerif".into(), size: 1.0, argb: -1,
        };
        let json = serde_json::to_string(&text).unwrap();
        assert!(json.contains("\"baselineY\":1.0"));
    }

    #[test]
    fn rejects_oversized_texture_asset_identifier() {
        let command = RenderCommand::Texture {
            asset: "a".repeat(MAX_ASSET_ID_BYTES + 1),
            x: 0.0, y: 0.0, width: 1.0, height: 1.0,
        };
        assert!(matches!(command.validate(), Err(CommandError::AssetIdTooLarge(_))));
    }

    #[test]
    fn rejects_unknown_operations() {
        let json = r#"{"schema":1,"width":1,"height":1,"commands":[{"op":"shader"}]}"#;
        assert!(Scene::from_json(json).is_err());
    }
}
