//! Bounded capture input and deterministic translator selection for FUTR.

use std::collections::BTreeMap;

use futr_core::Scene;
use thiserror::Error;

pub const MAX_PAYLOAD_BYTES: usize = 24 * 1024 * 1024;
pub const MAX_ASSET_COUNT: usize = 128;
pub const MAX_ASSET_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TOTAL_ASSET_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_IDENTIFIER_BYTES: usize = 128;
pub const MAX_VERSION_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureSource {
    pub format_id: String,
    pub format_version: String,
    pub platform_id: String,
    pub platform_version: Option<String>,
    pub loader_id: Option<String>,
    pub loader_version: Option<String>,
    pub extension_id: Option<String>,
    pub extension_version: Option<String>,
}

impl CaptureSource {
    pub fn new(
        format_id: impl Into<String>,
        format_version: impl Into<String>,
        platform_id: impl Into<String>,
    ) -> Result<Self, CaptureError> {
        let source = Self {
            format_id: format_id.into(),
            format_version: format_version.into(),
            platform_id: platform_id.into(),
            platform_version: None,
            loader_id: None,
            loader_version: None,
            extension_id: None,
            extension_version: None,
        };
        source.validate()?;
        Ok(source)
    }

    pub fn validate(&self) -> Result<(), CaptureError> {
        validate_id("format_id", &self.format_id)?;
        validate_text("format_version", &self.format_version, MAX_VERSION_BYTES)?;
        validate_id("platform_id", &self.platform_id)?;
        for (field, value) in [
            ("platform_version", &self.platform_version),
            ("loader_version", &self.loader_version),
            ("extension_version", &self.extension_version),
        ] {
            if let Some(value) = value {
                validate_optional_text(field, value, MAX_VERSION_BYTES)?;
            }
        }
        for (field, value) in [
            ("loader_id", &self.loader_id),
            ("extension_id", &self.extension_id),
        ] {
            if let Some(value) = value {
                validate_id(field, value)?;
            }
        }
        Ok(())
    }
}

fn validate_id(field: &'static str, value: &str) -> Result<(), CaptureError> {
    if value.is_empty()
        || value.len() > MAX_IDENTIFIER_BYTES
        || !value.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
        || !value.as_bytes()[0].is_ascii_lowercase() && !value.as_bytes()[0].is_ascii_digit()
    {
        return Err(CaptureError::InvalidIdentifier(field));
    }
    Ok(())
}

fn validate_text(field: &'static str, value: &str, max: usize) -> Result<(), CaptureError> {
    if value.trim().is_empty() || value.len() > max {
        return Err(CaptureError::InvalidText(field));
    }
    Ok(())
}

fn validate_optional_text(field: &'static str, value: &str, max: usize) -> Result<(), CaptureError> {
    if value.len() > max {
        return Err(CaptureError::InvalidText(field));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureDocument {
    source: CaptureSource,
    payload: Vec<u8>,
    assets: BTreeMap<String, Vec<u8>>,
}

impl CaptureDocument {
    pub fn new(
        source: CaptureSource,
        payload: Vec<u8>,
        assets: BTreeMap<String, Vec<u8>>,
    ) -> Result<Self, CaptureError> {
        source.validate()?;
        if payload.is_empty() || payload.len() > MAX_PAYLOAD_BYTES {
            return Err(CaptureError::InvalidPayloadSize(payload.len()));
        }
        if assets.len() > MAX_ASSET_COUNT {
            return Err(CaptureError::TooManyAssets(assets.len()));
        }
        let mut total = 0usize;
        for (id, bytes) in &assets {
            if id.is_empty() || id.len() > MAX_IDENTIFIER_BYTES {
                return Err(CaptureError::InvalidAssetId);
            }
            if bytes.is_empty() || bytes.len() > MAX_ASSET_BYTES {
                return Err(CaptureError::InvalidAssetSize { id: id.clone(), size: bytes.len() });
            }
            total = total.checked_add(bytes.len()).ok_or(CaptureError::AssetsTooLarge)?;
            if total > MAX_TOTAL_ASSET_BYTES {
                return Err(CaptureError::AssetsTooLarge);
            }
        }
        Ok(Self { source, payload, assets })
    }

    pub fn source(&self) -> &CaptureSource { &self.source }
    pub fn payload(&self) -> &[u8] { &self.payload }
    pub fn assets(&self) -> &BTreeMap<String, Vec<u8>> { &self.assets }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedOperation {
    pub operation: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationOutput {
    pub scene: Scene,
    pub unsupported: Vec<UnsupportedOperation>,
    pub diagnostics: Vec<String>,
}

pub trait Translator: Send + Sync {
    fn id(&self) -> &str;
    fn priority(&self) -> i32;
    fn supports(&self, source: &CaptureSource) -> bool;
    fn translate(&self, document: &CaptureDocument) -> Result<TranslationOutput, String>;
}

#[derive(Default)]
pub struct TranslatorRegistry {
    translators: Vec<Box<dyn Translator>>,
}

impl TranslatorRegistry {
    pub fn new() -> Self { Self::default() }

    pub fn register(&mut self, translator: Box<dyn Translator>) -> Result<(), CaptureError> {
        validate_id("translator_id", translator.id())?;
        if self.translators.iter().any(|item| item.id() == translator.id()) {
            return Err(CaptureError::DuplicateTranslator(translator.id().to_owned()));
        }
        self.translators.push(translator);
        self.translators.sort_by(|a, b| {
            b.priority().cmp(&a.priority()).then_with(|| a.id().cmp(b.id()))
        });
        Ok(())
    }

    pub fn translator_ids(&self) -> Vec<&str> {
        self.translators.iter().map(|item| item.id()).collect()
    }

    pub fn translate(&self, document: &CaptureDocument) -> Result<TranslationOutput, CaptureError> {
        let translator = self.translators.iter()
            .find(|item| item.supports(document.source()))
            .ok_or_else(|| CaptureError::NoTranslator(document.source().format_id.clone()))?;
        let output = translator.translate(document).map_err(|message| {
            CaptureError::TranslationFailed { translator: translator.id().to_owned(), message }
        })?;
        output.scene.validate().map_err(|error| CaptureError::InvalidOutput(error.to_string()))?;
        Ok(output)
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CaptureError {
    #[error("{0} is not a valid lowercase identifier")]
    InvalidIdentifier(&'static str),
    #[error("{0} is blank or exceeds its byte limit")]
    InvalidText(&'static str),
    #[error("capture payload size {0} is outside the supported range")]
    InvalidPayloadSize(usize),
    #[error("capture contains too many assets: {0}")]
    TooManyAssets(usize),
    #[error("invalid asset identifier")]
    InvalidAssetId,
    #[error("asset {id} has unsupported size {size}")]
    InvalidAssetSize { id: String, size: usize },
    #[error("combined asset data exceeds the supported limit")]
    AssetsTooLarge,
    #[error("translator ID is already registered: {0}")]
    DuplicateTranslator(String),
    #[error("no translator supports source format {0}")]
    NoTranslator(String),
    #[error("translator {translator} failed: {message}")]
    TranslationFailed { translator: String, message: String },
    #[error("translator produced an invalid scene: {0}")]
    InvalidOutput(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestTranslator { id: &'static str, priority: i32, supported: &'static str }
    impl Translator for TestTranslator {
        fn id(&self) -> &str { self.id }
        fn priority(&self) -> i32 { self.priority }
        fn supports(&self, source: &CaptureSource) -> bool { source.format_id == self.supported }
        fn translate(&self, _document: &CaptureDocument) -> Result<TranslationOutput, String> {
            Ok(TranslationOutput {
                scene: Scene::new(2, 2),
                unsupported: Vec::new(),
                diagnostics: Vec::new(),
            })
        }
    }

    fn document() -> CaptureDocument {
        CaptureDocument::new(
            CaptureSource::new("sample.trace", "1", "generic").unwrap(),
            vec![1, 2, 3],
            BTreeMap::new(),
        ).unwrap()
    }

    #[test]
    fn registry_orders_priority_then_id() {
        let mut registry = TranslatorRegistry::new();
        registry.register(Box::new(TestTranslator { id: "z.adapter", priority: 5, supported: "sample.trace" })).unwrap();
        registry.register(Box::new(TestTranslator { id: "b.adapter", priority: 10, supported: "sample.trace" })).unwrap();
        registry.register(Box::new(TestTranslator { id: "a.adapter", priority: 10, supported: "sample.trace" })).unwrap();
        assert_eq!(registry.translator_ids(), vec!["a.adapter", "b.adapter", "z.adapter"]);
    }

    #[test]
    fn rejects_duplicate_translator_ids() {
        let mut registry = TranslatorRegistry::new();
        registry.register(Box::new(TestTranslator { id: "same.adapter", priority: 1, supported: "sample.trace" })).unwrap();
        assert_eq!(
            registry.register(Box::new(TestTranslator { id: "same.adapter", priority: 2, supported: "sample.trace" })),
            Err(CaptureError::DuplicateTranslator("same.adapter".into()))
        );
    }

    #[test]
    fn reports_missing_translator() {
        let registry = TranslatorRegistry::new();
        assert_eq!(registry.translate(&document()).unwrap_err(), CaptureError::NoTranslator("sample.trace".into()));
    }

    #[test]
    fn validates_translator_output_before_returning() {
        struct Bad;
        impl Translator for Bad {
            fn id(&self) -> &str { "bad.adapter" }
            fn priority(&self) -> i32 { 0 }
            fn supports(&self, _: &CaptureSource) -> bool { true }
            fn translate(&self, _: &CaptureDocument) -> Result<TranslationOutput, String> {
                Ok(TranslationOutput { scene: Scene::new(0, 2), unsupported: vec![], diagnostics: vec![] })
            }
        }
        let mut registry = TranslatorRegistry::new();
        registry.register(Box::new(Bad)).unwrap();
        assert!(matches!(registry.translate(&document()), Err(CaptureError::InvalidOutput(_))));
    }

    #[test]
    fn selected_translator_failure_does_not_silently_fall_back() {
        struct Failing;
        impl Translator for Failing {
            fn id(&self) -> &str { "a.failing" }
            fn priority(&self) -> i32 { 10 }
            fn supports(&self, _: &CaptureSource) -> bool { true }
            fn translate(&self, _: &CaptureDocument) -> Result<TranslationOutput, String> {
                Err("source payload is malformed".into())
            }
        }

        let mut registry = TranslatorRegistry::new();
        registry.register(Box::new(Failing)).unwrap();
        registry.register(Box::new(TestTranslator {
            id: "z.fallback",
            priority: 1,
            supported: "sample.trace",
        })).unwrap();

        assert_eq!(
            registry.translate(&document()).unwrap_err(),
            CaptureError::TranslationFailed {
                translator: "a.failing".into(),
                message: "source payload is malformed".into(),
            }
        );
    }

    #[test]
    fn rejects_empty_capture_payload() {
        let result = CaptureDocument::new(
            CaptureSource::new("sample.trace", "1", "generic").unwrap(),
            Vec::new(),
            BTreeMap::new(),
        );
        assert!(matches!(result, Err(CaptureError::InvalidPayloadSize(0))));
    }
}
