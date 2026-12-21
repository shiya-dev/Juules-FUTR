//! Composes platform capture translators with FUTR's portable renderer.
//!
//! Platform adapters provide bounded CaptureDocument values. Translators turn
//! those documents into the stable scene IR; this pipeline renders that scene
//! without coupling source adapters to a particular host or transport.

use futr_capture::{
    CaptureDocument, CaptureError, TranslationOutput, Translator, TranslatorRegistry,
};
use futr_core::Color;
use futr_render::{RenderError, RgbaImage, render_scene};
use thiserror::Error;

pub struct CapturePipeline {
    translators: TranslatorRegistry,
    clear_color: Color,
}

impl Default for CapturePipeline {
    fn default() -> Self {
        Self::new(Color::rgba(0, 0, 0, 0))
    }
}

impl CapturePipeline {
    pub fn new(clear_color: Color) -> Self {
        Self {
            translators: TranslatorRegistry::new(),
            clear_color,
        }
    }

    pub fn register(&mut self, translator: Box<dyn Translator>) -> Result<(), CaptureError> {
        self.translators.register(translator)
    }

    pub fn translator_ids(&self) -> Vec<&str> {
        self.translators.translator_ids()
    }

    /// Translate one captured source document and render its supported scene.
    /// Unsupported operations and translator diagnostics are preserved verbatim.
    pub fn process(&self, document: &CaptureDocument) -> Result<PipelineOutput, PipelineError> {
        let translation = self.translators.translate(document)?;
        let image = render_scene(&translation.scene, self.clear_color)?;
        Ok(PipelineOutput { translation, image })
    }
}

#[derive(Debug)]
pub struct PipelineOutput {
    pub translation: TranslationOutput,
    pub image: RgbaImage,
}

#[derive(Debug, Error)]
pub enum PipelineError {
    #[error(transparent)]
    Capture(#[from] CaptureError),
    #[error(transparent)]
    Render(#[from] RenderError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use futr_capture::{CaptureSource, UnsupportedOperation};
    use futr_core::{DrawCommand, Scene};
    use std::collections::BTreeMap;

    struct RectangleTranslator;

    impl Translator for RectangleTranslator {
        fn id(&self) -> &str { "test.rectangle" }
        fn priority(&self) -> i32 { 10 }
        fn supports(&self, source: &CaptureSource) -> bool {
            source.format_id == "test.capture"
        }
        fn translate(
            &self,
            _document: &CaptureDocument,
        ) -> Result<TranslationOutput, String> {
            let mut scene = Scene::new(2, 2);
            scene.commands.push(DrawCommand::Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
                color: Color::rgba(255, 0, 0, 255),
            });
            Ok(TranslationOutput {
                scene,
                unsupported: vec![UnsupportedOperation {
                    operation: "animated_texture".into(),
                    reason: "the source adapter did not capture frame timing".into(),
                }],
                diagnostics: vec!["captured by test adapter".into()],
            })
        }
    }

    fn document() -> CaptureDocument {
        CaptureDocument::new(
            CaptureSource::new("test.capture", "1", "test.platform").unwrap(),
            vec![1],
            BTreeMap::new(),
        ).unwrap()
    }

    #[test]
    fn translates_then_renders_and_preserves_diagnostics() {
        let mut pipeline = CapturePipeline::default();
        pipeline.register(Box::new(RectangleTranslator)).unwrap();

        let output = pipeline.process(&document()).unwrap();

        assert_eq!(output.image.width(), 2);
        assert_eq!(output.image.height(), 2);
        assert_eq!(&output.image.pixels()[..4], &[255, 0, 0, 255]);
        assert_eq!(output.translation.unsupported.len(), 1);
        assert_eq!(output.translation.unsupported[0].operation, "animated_texture");
        assert_eq!(output.translation.diagnostics, vec!["captured by test adapter"]);
    }

    #[test]
    fn render_failure_is_not_hidden_by_the_pipeline() {
        struct TextTranslator;
        impl Translator for TextTranslator {
            fn id(&self) -> &str { "test.text" }
            fn priority(&self) -> i32 { 0 }
            fn supports(&self, _: &CaptureSource) -> bool { true }
            fn translate(&self, _: &CaptureDocument) -> Result<TranslationOutput, String> {
                let mut scene = Scene::new(2, 2);
                scene.commands.push(DrawCommand::Text {
                    x: 0.0,
                    y: 0.0,
                    text: "unsupported".into(),
                    color: Color::rgba(255, 255, 255, 255),
                    font_size: 12.0,
                });
                Ok(TranslationOutput {
                    scene,
                    unsupported: Vec::new(),
                    diagnostics: Vec::new(),
                })
            }
        }

        let mut pipeline = CapturePipeline::default();
        pipeline.register(Box::new(TextTranslator)).unwrap();
        assert!(matches!(
            pipeline.process(&document()),
            Err(PipelineError::Render(RenderError::UnsupportedCommand {
                index: 0,
                command: "text"
            }))
        ));
    }
}
