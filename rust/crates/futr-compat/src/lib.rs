//! Source capture envelopes and translator dispatch for FUTR.
//!
//! Capture payloads are untrusted data. Translators convert data into FUTR IR;
//! this crate never loads or executes captured code.

use futr_ir::Scene;
use std::collections::BTreeMap;
use std::fmt;

pub const MAX_PAYLOAD_BYTES: usize = 24 * 1024 * 1024;
pub const MAX_ASSET_COUNT: usize = 128;
pub const MAX_ASSET_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TOTAL_ASSET_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureSource {
    pub format_id: String,
    pub format_version: String,
    pub platform_id: String,
    pub platform_version: Option<String>,
    pub loader_id: Option<String>,
    pub loader_version: Option<String>,
    pub mod_id: Option<String>,
    pub mod_version: Option<String>,
}

impl CaptureSource {
    pub fn new(format_id: impl Into<String>, format_version: impl Into<String>, platform_id: impl Into<String>) -> Result<Self, CompatError> {
        let source = Self {
            format_id: format_id.into(),
            format_version: format_version.into(),
            platform_id: platform_id.into(),
            platform_version: None,
            loader_id: None,
            loader_version: None,
            mod_id: None,
            mod_version: None,
        };
        source.validate()?;
        Ok(source)
    }

    pub fn validate(&self) -> Result<(), CompatError> {
        validate_id(&self.format_id, "format_id")?;
        validate_text(&self.format_version, "format_version", 64)?;
        validate_id(&self.platform_id, "platform_id")?;
        for (value, field) in [
            (&self.loader_id, "loader_id"),
            (&self.mod_id, "mod_id"),
        ] {
            if let Some(id) = value { validate_id(id, field)?; }
        }
        for (value, field) in [
            (&self.platform_version, "platform_version"),
            (&self.loader_version, "loader_version"),
            (&self.mod_version, "mod_version"),
        ] {
            if let Some(text) = value { validate_optional_text(text, field, 64)?; }
        }
        Ok(())
    }
}

fn valid_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 128
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(c))
}

fn validate_id(value: &str, field: &'static str) -> Result<(), CompatError> {
    if valid_id(value) { Ok(()) } else { Err(CompatError::InvalidField(field)) }
}

fn validate_text(value: &str, field: &'static str, max: usize) -> Result<(), CompatError> {
    if value.trim().is_empty() || value.len() > max { Err(CompatError::InvalidField(field)) } else { Ok(()) }
}
fn validate_optional_text(value: &str, field: &'static str, max: usize) -> Result<(), CompatError> {
    if value.len() > max { Err(CompatError::InvalidField(field)) } else { Ok(()) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompatError {
    InvalidField(&'static str),
    PayloadSize(usize),
    TooManyAssets(usize),
    AssetSize(String, usize),
    TotalAssetSize(usize),
    DuplicateTranslator(String),
    InvalidTranslatorId(String),
    NoTranslator(String),
    TranslatorFailed(String),
    Scene(String),
}

impl fmt::Display for CompatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidField(name) => write!(f, "invalid capture field: {name}"),
            Self::PayloadSize(n) => write!(f, "capture payload size outside 1..={MAX_PAYLOAD_BYTES}: {n}"),
            Self::TooManyAssets(n) => write!(f, "too many capture assets: {n}"),
            Self::AssetSize(id, n) => write!(f, "asset {id:?} size outside 1..={MAX_ASSET_BYTES}: {n}"),
            Self::TotalAssetSize(n) => write!(f, "combined capture assets exceed {MAX_TOTAL_ASSET_BYTES} bytes: {n}"),
            Self::DuplicateTranslator(id) => write!(f, "duplicate FUTR translator ID: {id}"),
            Self::InvalidTranslatorId(id) => write!(f, "invalid FUTR translator ID: {id}"),
            Self::NoTranslator(id) => write!(f, "no FUTR translator supports source format: {id}"),
            Self::TranslatorFailed(message) => write!(f, "FUTR translator failed: {message}"),
            Self::Scene(message) => write!(f, "invalid FUTR scene: {message}"),
        }
    }
}
impl std::error::Error for CompatError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureDocument {
    pub source: CaptureSource,
    payload: Vec<u8>,
    assets: BTreeMap<String, Vec<u8>>,
}
impl CaptureDocument {
    pub fn new(source: CaptureSource, payload: Vec<u8>, assets: BTreeMap<String, Vec<u8>>) -> Result<Self, CompatError> {
        source.validate()?;
        if payload.is_empty() || payload.len() > MAX_PAYLOAD_BYTES { return Err(CompatError::PayloadSize(payload.len())); }
        if assets.len() > MAX_ASSET_COUNT { return Err(CompatError::TooManyAssets(assets.len())); }
        let mut total = 0usize;
        for (id, bytes) in &assets {
            if id.trim().is_empty() || id.len() > 128 { return Err(CompatError::InvalidField("asset_id")); }
            if bytes.is_empty() || bytes.len() > MAX_ASSET_BYTES { return Err(CompatError::AssetSize(id.clone(), bytes.len())); }
            total = total.checked_add(bytes.len()).ok_or(CompatError::TotalAssetSize(usize::MAX))?;
            if total > MAX_TOTAL_ASSET_BYTES { return Err(CompatError::TotalAssetSize(total)); }
        }
        Ok(Self { source, payload, assets })
    }
    pub fn payload(&self) -> &[u8] { &self.payload }
    pub fn assets(&self) -> &BTreeMap<String, Vec<u8>> { &self.assets }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TranslationResult {
    pub scene: Scene,
    pub unsupported_operations: Vec<String>,
    pub diagnostics: Vec<String>,
}
impl TranslationResult {
    pub fn new(scene: Scene, unsupported_operations: Vec<String>, diagnostics: Vec<String>) -> Result<Self, CompatError> {
        let result = Self { scene, unsupported_operations, diagnostics };
        result.validate()?;
        Ok(result)
    }

    pub fn validate(&self) -> Result<(), CompatError> {
        self.scene.validate().map_err(|error| CompatError::Scene(error.to_string()))?;
        for message in self.unsupported_operations.iter().chain(self.diagnostics.iter()) {
            if message.trim().is_empty() || message.len() > 512 {
                return Err(CompatError::InvalidField("translation_message"));
            }
        }
        Ok(())
    }

    pub fn is_complete(&self) -> bool { self.unsupported_operations.is_empty() }
}

pub trait Translator: Send + Sync {
    fn id(&self) -> &str;
    fn priority(&self) -> i32 { 0 }
    fn supports(&self, source: &CaptureSource) -> bool;
    fn translate(&self, document: &CaptureDocument) -> Result<TranslationResult, CompatError>;
}

pub struct TranslatorRegistry {
    translators: Vec<Box<dyn Translator>>,
}
impl Default for TranslatorRegistry {
    fn default() -> Self { Self::new() }
}
impl TranslatorRegistry {
    pub fn new() -> Self { Self { translators: Vec::new() } }
    pub fn with_builtin() -> Self {
        let mut registry = Self::new();
        registry.register(FutrIrJsonTranslator).expect("built-in translator ID is valid");
        registry
    }
    pub fn register<T: Translator + 'static>(&mut self, translator: T) -> Result<(), CompatError> {
        let id = translator.id();
        if !valid_translator_id(id) { return Err(CompatError::InvalidTranslatorId(id.to_owned())); }
        if self.translators.iter().any(|item| item.id() == id) { return Err(CompatError::DuplicateTranslator(id.to_owned())); }
        self.translators.push(Box::new(translator));
        self.translators.sort_by(|a, b| b.priority().cmp(&a.priority()).then_with(|| a.id().cmp(b.id())));
        Ok(())
    }
    pub fn translator_ids(&self) -> Vec<&str> {
        let mut ids: Vec<_> = self.translators.iter().map(|t| t.id()).collect();
        ids.sort_unstable();
        ids
    }
    pub fn translate(&self, document: &CaptureDocument) -> Result<TranslationResult, CompatError> {
        let selected = self.translators.iter().find(|t| t.supports(&document.source))
            .ok_or_else(|| CompatError::NoTranslator(document.source.format_id.clone()))?;
        let result = selected.translate(document)?;
        result.validate()?;
        Ok(result)
    }
}
fn valid_translator_id(id: &str) -> bool { valid_id(id) }

pub struct FutrIrJsonTranslator;
impl Translator for FutrIrJsonTranslator {
    fn id(&self) -> &str { "futr.builtin.ir-json" }
    fn priority(&self) -> i32 { 1000 }
    fn supports(&self, source: &CaptureSource) -> bool {
        source.format_id == "futr-ir-json" && source.format_version == "1"
    }
    fn translate(&self, document: &CaptureDocument) -> Result<TranslationResult, CompatError> {
        let json = std::str::from_utf8(document.payload()).map_err(|_| CompatError::Scene("capture payload is not UTF-8".into()))?;
        let scene = Scene::from_json(json).map_err(|error| CompatError::Scene(error.to_string()))?;
        TranslationResult::new(scene, Vec::new(), Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn source() -> CaptureSource { CaptureSource::new("futr-ir-json", "1", "test").unwrap() }

    #[test]
    fn enforces_payload_and_asset_bounds() {
        assert!(CaptureDocument::new(source(), vec![], BTreeMap::new()).is_err());
        let mut assets = BTreeMap::new();
        assets.insert("a".into(), vec![1; MAX_ASSET_BYTES + 1]);
        assert!(CaptureDocument::new(source(), vec![1], assets).is_err());
    }

    #[test]
    fn builtin_translator_decodes_schema_one() {
        let mut registry = TranslatorRegistry::with_builtin();
        let document = CaptureDocument::new(source(), br#"{"schema":1,"width":1,"height":1,"commands":[]}"#.to_vec(), BTreeMap::new()).unwrap();
        let result = registry.translate(&document).unwrap();
        assert!(result.is_complete());
        assert_eq!(result.scene.width, 1);
        assert_eq!(registry.translator_ids(), vec!["futr.builtin.ir-json"]);
        // Registration rejects duplicate identifiers.
        assert!(registry.register(FutrIrJsonTranslator).is_err());
    }
    #[test]
    fn translation_result_rejects_invalid_scene_and_messages() {
        let invalid_scene = Scene { schema: 2, width: 1, height: 1, commands: Vec::new() };
        assert!(TranslationResult::new(invalid_scene, Vec::new(), Vec::new()).is_err());

        let valid_scene = Scene::new(1, 1, Vec::new()).unwrap();
        assert!(TranslationResult::new(valid_scene, vec![" ".into()], Vec::new()).is_err());
    }

    struct InvalidTranslator;
    impl Translator for InvalidTranslator {
        fn id(&self) -> &str { "test.invalid-scene" }
        fn supports(&self, source: &CaptureSource) -> bool { source.format_id == "test-invalid" }
        fn translate(&self, _document: &CaptureDocument) -> Result<TranslationResult, CompatError> {
            Ok(TranslationResult {
                scene: Scene { schema: 99, width: 1, height: 1, commands: Vec::new() },
                unsupported_operations: Vec::new(),
                diagnostics: Vec::new(),
            })
        }
    }

    #[test]
    fn registry_validates_directly_constructed_translator_results() {
        let mut registry = TranslatorRegistry::new();
        registry.register(InvalidTranslator).unwrap();
        let source = CaptureSource::new("test-invalid", "1", "test").unwrap();
        let document = CaptureDocument::new(source, vec![0], BTreeMap::new()).unwrap();
        assert!(registry.translate(&document).is_err());
    }

}
