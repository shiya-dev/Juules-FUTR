//! FUTR's portable scene representation (schema 1).
//!
//! This crate intentionally contains data and validation only. Rendering,
//! capture adapters, and process transport belong in separate crates.

use serde::{Deserialize, Serialize};
use std::fmt;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_DIMENSION: u32 = 4096;
pub const MAX_COMMANDS: usize = 100_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub schema: u32,
    pub width: u32,
    pub height: u32,
    pub commands: Vec<RenderCommand>,
}

impl Scene {
    pub fn new(width: u32, height: u32, commands: Vec<RenderCommand>) -> Result<Self, ValidationError> {
        let scene = Self { schema: SCHEMA_VERSION, width, height, commands };
        scene.validate()?;
        Ok(scene)
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.schema != SCHEMA_VERSION {
            return Err(ValidationError::UnsupportedSchema(self.schema));
        }
        if !(1..=MAX_DIMENSION).contains(&self.width) {
            return Err(ValidationError::InvalidDimension("width", self.width));
        }
        if !(1..=MAX_DIMENSION).contains(&self.height) {
            return Err(ValidationError::InvalidDimension("height", self.height));
        }
        if self.commands.len() > MAX_COMMANDS {
            return Err(ValidationError::TooManyCommands(self.commands.len()));
        }
        for (index, command) in self.commands.iter().enumerate() {
            command.validate(index)?;
        }
        Ok(())
    }

    pub fn from_json(input: &str) -> Result<Self, SceneError> {
        let scene: Self = serde_json::from_str(input).map_err(SceneError::Json)?;
        scene.validate().map_err(SceneError::Validation)?;
        Ok(scene)
    }

    pub fn to_json(&self) -> Result<String, SceneError> {
        self.validate().map_err(SceneError::Validation)?;
        serde_json::to_string(self).map_err(SceneError::Json)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum RenderCommand {
    Push,
    Pop,
    Translate { x: f64, y: f64 },
    Scale { x: f64, y: f64 },
    Rotate { degrees: f64 },
    Clip { x: f64, y: f64, width: f64, height: f64 },
    FillRect { x: f64, y: f64, width: f64, height: f64, argb: i32 },
    StrokeRect { x: f64, y: f64, width: f64, height: f64, #[serde(rename = "lineWidth")] line_width: f64, argb: i32 },
    RoundRect { x: f64, y: f64, width: f64, height: f64, radius: f64, argb: i32 },
    Text {
        text: String,
        x: f64,
        #[serde(rename = "baselineY")]
        baseline_y: f64,
        font: String,
        size: f64,
        argb: i32,
    },
    Texture { #[serde(rename = "asset")] asset_id: String, x: f64, y: f64, width: f64, height: f64 },
}

impl RenderCommand {
    fn validate(&self, index: usize) -> Result<(), ValidationError> {
        let values: Vec<f64> = match self {
            Self::Push | Self::Pop => vec![],
            Self::Translate { x, y } | Self::Scale { x, y } => vec![*x, *y],
            Self::Rotate { degrees } => vec![*degrees],
            Self::Clip { x, y, width, height }
            | Self::FillRect { x, y, width, height, .. }
            | Self::Texture { x, y, width, height, .. } => vec![*x, *y, *width, *height],
            Self::StrokeRect { x, y, width, height, line_width, .. } => {
                vec![*x, *y, *width, *height, *line_width]
            }
            Self::RoundRect { x, y, width, height, radius, .. } => {
                vec![*x, *y, *width, *height, *radius]
            }
            Self::Text { x, baseline_y, size, .. } => vec![*x, *baseline_y, *size],
        };
        if values.iter().any(|value| !value.is_finite()) {
            return Err(ValidationError::NonFiniteNumber(index));
        }
        match self {
            Self::Texture { asset_id, .. } if asset_id.trim().is_empty() => {
                return Err(ValidationError::EmptyAssetId(index));
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    UnsupportedSchema(u32),
    InvalidDimension(&'static str, u32),
    TooManyCommands(usize),
    NonFiniteNumber(usize),
    EmptyAssetId(usize),
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchema(schema) => write!(f, "unsupported FUTR scene schema: {schema}"),
            Self::InvalidDimension(name, value) => write!(f, "invalid scene {name}: {value} (expected 1..={MAX_DIMENSION})"),
            Self::TooManyCommands(count) => write!(f, "too many render commands: {count} (maximum {MAX_COMMANDS})"),
            Self::NonFiniteNumber(index) => write!(f, "command {index} contains a non-finite number"),
            Self::EmptyAssetId(index) => write!(f, "texture command {index} has an empty assetId"),
        }
    }
}

impl std::error::Error for ValidationError {}

#[derive(Debug)]
pub enum SceneError {
    Json(serde_json::Error),
    Validation(ValidationError),
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "invalid scene JSON: {error}"),
            Self::Validation(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SceneError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_one_round_trips() {
        let json = r#"{"schema":1,"width":640,"height":360,"commands":[{"op":"fillRect","x":0.0,"y":0.0,"width":640.0,"height":360.0,"argb":-15132391},{"op":"text","text":"FUTR","x":24.0,"baselineY":42.0,"font":"SansSerif","size":24.0,"argb":-1}]}"#;
        let scene = Scene::from_json(json).unwrap();
        assert_eq!(scene.commands.len(), 2);
        let encoded = scene.to_json().unwrap();
        assert_eq!(Scene::from_json(&encoded).unwrap(), scene);
    }

    #[test]
    fn rejects_unknown_operations_and_bad_dimensions() {
        let unknown = r#"{"schema":1,"width":1,"height":1,"commands":[{"op":"runCode"}]}"#;
        assert!(Scene::from_json(unknown).is_err());
        assert!(Scene::new(0, 1, vec![]).is_err());
    }

    #[test]
    fn rejects_non_finite_numbers() {
        let scene = Scene {
            schema: 1,
            width: 1,
            height: 1,
            commands: vec![RenderCommand::Rotate { degrees: f64::NAN }],
        };
        assert!(matches!(scene.validate(), Err(ValidationError::NonFiniteNumber(0))));
    }
}
