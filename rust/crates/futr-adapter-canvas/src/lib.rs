//! Portable Canvas 2D capture adapter.
//!
//! This crate consumes explicit JSON capture documents emitted by a browser
//! integration or application SDK. It does not inject into or automatically
//! instrument arbitrary web pages.

use futr_compat::{CaptureDocument, CaptureSource, CompatError, TranslationResult, Translator};
use futr_ir::{RenderCommand, Scene};
use serde::Deserialize;

pub const CANVAS_FORMAT_ID: &str = "canvas2d";
pub const CANVAS_FORMAT_VERSION: &str = "1";
pub const MAX_CAPTURE_COMMANDS: usize = 65_536;
pub const MAX_SAVE_DEPTH: usize = 128;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CanvasCapture {
    width: u32,
    height: u32,
    commands: Vec<CanvasCommand>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CanvasCommand {
    op: String,
    #[serde(default)]
    x: Option<f64>,
    #[serde(default)]
    y: Option<f64>,
    #[serde(default)]
    width: Option<f64>,
    #[serde(default)]
    height: Option<f64>,
    #[serde(default)]
    line_width: Option<f64>,
    #[serde(default)]
    radius: Option<f64>,
    #[serde(default)]
    radians: Option<f64>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    font: Option<String>,
    #[serde(default)]
    style: Option<String>,
    #[serde(default)]
    asset_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasAdapterError {
    InvalidCapture(String),
    InvalidState(String),
}

impl std::fmt::Display for CanvasAdapterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidCapture(message) => write!(f, "invalid Canvas 2D capture: {message}"),
            Self::InvalidState(message) => write!(f, "invalid Canvas 2D drawing state: {message}"),
        }
    }
}

impl std::error::Error for CanvasAdapterError {}

pub struct Canvas2dTranslator;

impl Canvas2dTranslator {
    pub fn new() -> Self {
        Self
    }

    fn convert(&self, document: &CaptureDocument) -> Result<TranslationResult, CompatError> {
        let payload = std::str::from_utf8(document.payload())
            .map_err(|error| CompatError::TranslatorFailed(format!("Canvas capture is not UTF-8: {error}")))?;
        let capture: CanvasCapture = serde_json::from_str(payload)
            .map_err(|error| CompatError::TranslatorFailed(format!("Canvas capture JSON is invalid: {error}")))?;
        if capture.commands.len() > MAX_CAPTURE_COMMANDS {
            return Err(CompatError::TranslatorFailed(format!(
                "Canvas capture exceeds {MAX_CAPTURE_COMMANDS} commands"
            )));
        }

        let mut commands = Vec::with_capacity(capture.commands.len());
        let mut unsupported = Vec::new();
        let mut diagnostics = Vec::new();
        let mut save_depth = 0usize;

        for (index, source) in capture.commands.into_iter().enumerate() {
            let converted = match source.op.as_str() {
                "save" => {
                    if save_depth >= MAX_SAVE_DEPTH {
                        return Err(CompatError::TranslatorFailed(format!(
                            "Canvas save stack exceeds {MAX_SAVE_DEPTH} at command {index}"
                        )));
                    }
                    save_depth += 1;
                    Some(RenderCommand::Push)
                }
                "restore" => {
                    if save_depth == 0 {
                        return Err(CompatError::TranslatorFailed(format!(
                            "Canvas restore underflow at command {index}"
                        )));
                    }
                    save_depth -= 1;
                    Some(RenderCommand::Pop)
                }
                "translate" => Some(RenderCommand::Translate {
                    x: number(source.x, "x", index)?,
                    y: number(source.y, "y", index)?,
                }),
                "scale" => Some(RenderCommand::Scale {
                    x: number(source.x, "x", index)?,
                    y: number(source.y, "y", index)?,
                }),
                "rotate" => Some(RenderCommand::Rotate {
                    degrees: number(source.radians, "radians", index)?.to_degrees(),
                }),
                "clipRect" => Some(RenderCommand::Clip {
                    x: number(source.x, "x", index)?,
                    y: number(source.y, "y", index)?,
                    width: number(source.width, "width", index)?,
                    height: number(source.height, "height", index)?,
                }),
                "fillRect" => {
                    if let Some(argb) = color(&source.style) {
                        Some(RenderCommand::FillRect {
                            x: number(source.x, "x", index)?,
                            y: number(source.y, "y", index)?,
                            width: number(source.width, "width", index)?,
                            height: number(source.height, "height", index)?,
                            argb,
                        })
                    } else {
                        mark_unsupported_style(index, "fillRect", &mut unsupported, &mut diagnostics);
                        None
                    }
                }
                "strokeRect" => {
                    if let Some(argb) = color(&source.style) {
                        Some(RenderCommand::StrokeRect {
                            x: number(source.x, "x", index)?,
                            y: number(source.y, "y", index)?,
                            width: number(source.width, "width", index)?,
                            height: number(source.height, "height", index)?,
                            line_width: number(source.line_width, "lineWidth", index)?,
                            argb,
                        })
                    } else {
                        mark_unsupported_style(index, "strokeRect", &mut unsupported, &mut diagnostics);
                        None
                    }
                }
                "roundRect" => {
                    if let Some(argb) = color(&source.style) {
                        Some(RenderCommand::RoundRect {
                            x: number(source.x, "x", index)?,
                            y: number(source.y, "y", index)?,
                            width: number(source.width, "width", index)?,
                            height: number(source.height, "height", index)?,
                            radius: number(source.radius, "radius", index)?,
                            argb,
                        })
                    } else {
                        mark_unsupported_style(index, "roundRect", &mut unsupported, &mut diagnostics);
                        None
                    }
                }
                "fillText" => {
                    let Some(style) = color(&source.style) else {
                        unsupported.push(format!("canvas2d.fillText(color)@{index}"));
                        diagnostics.push(format!("Skipped Canvas fillText at command {index}: unsupported color syntax"));
                        continue;
                    };
                    let text = source.text.ok_or_else(|| CompatError::TranslatorFailed(format!(
                        "Canvas fillText at command {index} is missing text"
                    )))?;
                    let (font, size) = parse_canvas_font(source.font.as_deref().ok_or_else(|| {
                        CompatError::TranslatorFailed(format!("Canvas fillText at command {index} is missing font"))
                    })?).map_err(|message| CompatError::TranslatorFailed(format!("{message} at command {index}")))?;
                    Some(RenderCommand::Text {
                        text,
                        x: number(source.x, "x", index)?,
                        baseline_y: number(source.y, "y", index)?,
                        font,
                        size,
                        argb: style,
                    })
                }
                "drawImage" => {
                    let asset_id = source.asset_id.ok_or_else(|| CompatError::TranslatorFailed(format!(
                        "Canvas drawImage at command {index} is missing assetId"
                    )))?;
                    if !document.assets().contains_key(&asset_id) {
                        return Err(CompatError::TranslatorFailed(format!(
                            "Canvas drawImage at command {index} references missing capture asset {asset_id:?}"
                        )));
                    }
                    Some(RenderCommand::Texture {
                        asset_id,
                        x: number(source.x, "x", index)?,
                        y: number(source.y, "y", index)?,
                        width: number(source.width, "width", index)?,
                        height: number(source.height, "height", index)?,
                    })
                },
                _ => {
                    unsupported.push(format!("canvas2d.{}@{index}", safe_operation_name(&source.op)));
                    diagnostics.push(format!("Skipped unsupported Canvas operation {:?} at command {index}", safe_operation_name(&source.op)));
                    None
                }
            };

            if let Some(command) = converted {
                commands.push(command);
            }
        }

        if save_depth != 0 {
            return Err(CompatError::TranslatorFailed(format!(
                "Canvas capture ended with {save_depth} un-restored save operations"
            )));
        }

        let scene = Scene::new(capture.width, capture.height, commands)
            .map_err(|error| CompatError::Scene(error.to_string()))?;
        TranslationResult::new(scene, unsupported, diagnostics)
    }
}

impl Default for Canvas2dTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl Translator for Canvas2dTranslator {
    fn id(&self) -> &str {
        "futr.adapter.canvas2d"
    }

    fn supports(&self, source: &CaptureSource) -> bool {
        source.format_id == CANVAS_FORMAT_ID && source.format_version == CANVAS_FORMAT_VERSION
    }

    fn translate(&self, document: &CaptureDocument) -> Result<TranslationResult, CompatError> {
        if !self.supports(&document.source) {
            return Err(CompatError::TranslatorFailed(format!(
                "Canvas 2D adapter does not support {}@{}",
                document.source.format_id, document.source.format_version
            )));
        }
        self.convert(document)
    }
}

fn mark_unsupported_style(
    index: usize,
    operation: &str,
    unsupported: &mut Vec<String>,
    diagnostics: &mut Vec<String>,
) {
    unsupported.push(format!("canvas2d.{operation}(style)@{index}"));
    diagnostics.push(format!(
        "Skipped Canvas {operation} at command {index}: unsupported color syntax"
    ));
}

fn number(value: Option<f64>, name: &str, index: usize) -> Result<f64, CompatError> {
    let number = value.ok_or_else(|| CompatError::TranslatorFailed(format!(
        "Canvas command {index} is missing {name}"
    )))?;
    if !number.is_finite() {
        return Err(CompatError::TranslatorFailed(format!(
            "Canvas command {index} has non-finite {name}"
        )));
    }
    Ok(number)
}

fn safe_operation_name(value: &str) -> &str {
    if value.len() <= 64 && value.is_ascii()
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        value
    } else {
        "unknown"
    }
}

fn parse_canvas_font(value: &str) -> Result<(String, f64), String> {
    if value.len() > 256 {
        return Err("Canvas font declaration exceeds 256 bytes".into());
    }
    let (size, family) = value.split_once("px")
        .ok_or_else(|| "Canvas font must use '<size>px <family>' syntax".to_owned())?;
    let size = size.trim().split_whitespace().last()
        .ok_or_else(|| "Canvas font size is missing".to_owned())?
        .parse::<f64>()
        .map_err(|_| "Canvas font size is invalid".to_owned())?;
    let family = family.trim().trim_matches(|character| character == '"' || character == '\'');
    if !size.is_finite() || size <= 0.0 || family.is_empty() || family.len() > 128 {
        return Err("Canvas font size/family is outside supported limits".into());
    }
    Ok((family.to_owned(), size))
}

fn color(value: &Option<String>) -> Option<i32> {
    let value = value.as_deref()?.trim();
    if let Some(hex) = value.strip_prefix('#') {
        let parsed = match hex.len() {
            6 => {
                let rgb = u32::from_str_radix(hex, 16).ok()?;
                0xff00_0000 | rgb
            }
            8 => {
                let rgba = u32::from_str_radix(hex, 16).ok()?;
                ((rgba & 0xff) << 24) | (rgba >> 8)
            }
            _ => return None,
        };
        return Some(parsed as i32);
    }
    let (name, body) = value.split_once('(')?;
    let parts: Vec<_> = body.strip_suffix(')')?.split(',').map(str::trim).collect();
    let (r, g, b, a) = match (name.trim(), parts.as_slice()) {
        ("rgb", [r, g, b]) => (r.parse::<u8>().ok()?, g.parse::<u8>().ok()?, b.parse::<u8>().ok()?, 255u8),
        ("rgba", [r, g, b, a]) => {
            let alpha = a.parse::<f64>().ok()?;
            if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
                return None;
            }
            (r.parse::<u8>().ok()?, g.parse::<u8>().ok()?, b.parse::<u8>().ok()?, (alpha * 255.0).round() as u8)
        }
        _ => return None,
    };
    Some(((u32::from(a) << 24) | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn document(payload: &str) -> CaptureDocument {
        document_with_assets(payload, BTreeMap::new())
    }

    fn document_with_assets(payload: &str, assets: BTreeMap<String, Vec<u8>>) -> CaptureDocument {
        CaptureDocument::new(
            CaptureSource::new(CANVAS_FORMAT_ID, CANVAS_FORMAT_VERSION, "browser").unwrap(),
            payload.as_bytes().to_vec(),
            assets,
        ).unwrap()
    }

    #[test]
    fn translates_rect_text_transform_and_image_commands() {
        let payload = r##"{
            "width":320,"height":180,
            "commands":[
                {"op":"save"},
                {"op":"translate","x":4,"y":5},
                {"op":"fillRect","x":0,"y":0,"width":100,"height":40,"style":"#336699"},
                {"op":"strokeRect","x":1,"y":2,"width":30,"height":20,"lineWidth":2,"style":"rgba(255,0,0,0.5)"},
                {"op":"rotate","radians":1.5707963267948966},
                {"op":"fillText","text":"FUTR","x":12,"y":30,"font":"20px Arial","style":"rgb(1,2,3)"},
                {"op":"drawImage","assetId":"logo","x":8,"y":9,"width":32,"height":32},
                {"op":"restore"}
            ]
        }"##;
        let mut assets = BTreeMap::new();
        assets.insert("logo".into(), vec![1, 2, 3]);
        let result = Canvas2dTranslator.translate(&document_with_assets(payload, assets)).unwrap();
        assert!(result.is_complete());
        assert_eq!(result.scene.width, 320);
        assert_eq!(result.scene.commands.len(), 8);
        assert!(matches!(result.scene.commands[2], RenderCommand::FillRect { argb: 0xff33_6699u32 as i32, .. }));
        assert!(matches!(result.scene.commands[4], RenderCommand::Rotate { degrees, .. } if (degrees - 90.0).abs() < 0.0001));
        assert!(matches!(result.scene.commands[5], RenderCommand::Text { ref font, size: 20.0, .. } if font == "Arial"));
    }

    #[test]
    fn records_unsupported_canvas_operations_without_executing_them() {
        let result = Canvas2dTranslator.translate(&document(
            r#"{"width":8,"height":8,"commands":[{"op":"bezierCurveTo"},{"op":"fill"}]}"#
        )).unwrap();
        assert_eq!(result.unsupported_operations.len(), 2);
        assert!(!result.is_complete());
    }

    #[test]
    fn rejects_unbalanced_save_restore_and_excessive_input() {
        assert!(Canvas2dTranslator.translate(&document(
            r#"{"width":8,"height":8,"commands":[{"op":"restore"}]}"#
        )).is_err());
        assert!(Canvas2dTranslator.translate(&document(
            r#"{"width":8,"height":8,"commands":[{"op":"save"}]}"#
        )).is_err());
        assert!(Canvas2dTranslator.translate(&document(
            r#"{"width":8,"height":8,"commands":[{"op":"drawImage","assetId":"missing","x":0,"y":0,"width":1,"height":1}]}"#
        )).is_err());
        let deep = (0..=MAX_SAVE_DEPTH)
            .map(|_| r#"{"op":"save"}"#)
            .collect::<Vec<_>>()
            .join(",");
        let payload = format!(r#"{{"width":8,"height":8,"commands":[{deep}]}}"#);
        assert!(Canvas2dTranslator.translate(&document(&payload)).is_err());
    }

    #[test]
    fn parses_common_canvas_colors_and_rejects_unsupported_syntax() {
        assert_eq!(color(&Some("#112233".into())), Some(0xff11_2233u32 as i32));
        assert_eq!(color(&Some("#11223380".into())), Some(0x8011_2233u32 as i32));
        assert_eq!(color(&Some("rgba(1,2,3,0.5)".into())), Some(0x8001_0203u32 as i32));
        assert_eq!(color(&Some("url(#gradient)".into())), None);
    }
}
