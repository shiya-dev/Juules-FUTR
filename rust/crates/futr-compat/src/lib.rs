//! Source capture envelopes and translator dispatch for FUTR.
//!
//! Capture payloads are untrusted data. Translators convert data into FUTR IR;
//! this crate never loads or executes captured code.

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use futr_ir::Scene;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

pub const MAX_PAYLOAD_BYTES: usize = 24 * 1024 * 1024;
pub const MAX_ASSET_COUNT: usize = 128;
pub const MAX_ASSET_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TOTAL_ASSET_BYTES: usize = 16 * 1024 * 1024;
/// Maximum encoded size of a replay document, including JSON and base64 overhead.
pub const MAX_REPLAY_BYTES: usize = 56 * 1024 * 1024;
const REPLAY_FORMAT: &str = "futr-capture";
const REPLAY_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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

    /// Serialize a capture and its assets into a portable, versioned replay file.
    /// The file contains data only; it never stores executable code.
    pub fn to_replay_json(&self) -> Result<String, CompatError> {
        self.source.validate()?;
        let envelope = ReplayEnvelope {
            format: REPLAY_FORMAT.to_owned(),
            version: REPLAY_VERSION,
            source: self.source.clone(),
            payload_base64: BASE64.encode(&self.payload),
            assets_base64: self.assets.iter()
                .map(|(id, bytes)| (id.clone(), BASE64.encode(bytes)))
                .collect(),
        };
        let encoded = serde_json::to_string(&envelope)
            .map_err(|_| CompatError::InvalidField("replay_encoding"))?;
        if encoded.len() > MAX_REPLAY_BYTES {
            return Err(CompatError::PayloadSize(encoded.len()));
        }
        Ok(encoded)
    }

    /// Load an untrusted replay file while enforcing the same capture limits
    /// used by live adapters. Unknown fields and replay versions are rejected.
    pub fn from_replay_json(input: &str) -> Result<Self, CompatError> {
        if input.is_empty() || input.len() > MAX_REPLAY_BYTES {
            return Err(CompatError::PayloadSize(input.len()));
        }
        let envelope: ReplayEnvelope = serde_json::from_str(input)
            .map_err(|_| CompatError::InvalidField("replay_json"))?;
        if envelope.format != REPLAY_FORMAT || envelope.version != REPLAY_VERSION {
            return Err(CompatError::InvalidField("replay_version"));
        }
        let payload = BASE64.decode(envelope.payload_base64)
            .map_err(|_| CompatError::InvalidField("replay_payload"))?;
        let mut assets = BTreeMap::new();
        for (id, encoded) in envelope.assets_base64 {
            let bytes = BASE64.decode(encoded)
                .map_err(|_| CompatError::InvalidField("replay_asset"))?;
            if assets.insert(id, bytes).is_some() {
                return Err(CompatError::InvalidField("duplicate_replay_asset"));
            }
        }
        Self::new(envelope.source, payload, assets)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplayEnvelope {
    format: String,
    version: u32,
    source: CaptureSource,
    #[serde(rename = "payloadBase64")]
    payload_base64: String,
    #[serde(rename = "assetsBase64")]
    assets_base64: BTreeMap<String, String>,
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
    fn capture_replay_round_trips_payload_source_and_assets() {
        let mut assets = BTreeMap::new();
        assets.insert("ui.logo".into(), vec![0, 1, 2, 255]);
        let source = CaptureSource::new("futr-ir-json", "1", "fabric").unwrap();
        let document = CaptureDocument::new(source, br#"{"schema":1}"#.to_vec(), assets).unwrap();
        let replay = document.to_replay_json().unwrap();
        let restored = CaptureDocument::from_replay_json(&replay).unwrap();
        assert_eq!(restored, document);
    }

    #[test]
    fn replay_rejects_unknown_versions_and_oversized_input() {
        let wrong_version = r#"{"format":"futr-capture","version":2,"source":{"format_id":"futr-ir-json","format_version":"1","platform_id":"fabric","platform_version":null,"loader_id":null,"loader_version":null,"mod_id":null,"mod_version":null},"payloadBase64":"AA==","assetsBase64":{}}"#;
        assert!(CaptureDocument::from_replay_json(wrong_version).is_err());
        assert!(CaptureDocument::from_replay_json(&" ".repeat(MAX_REPLAY_BYTES + 1)).is_err());
    }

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


/// Declares the operations and resource limits a renderer can consume.
///
/// Operation IDs are stable FUTR names (for example, `fillRect` and `text`),
/// not source-runtime method names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendCapabilities {
    pub id: String,
    pub schema_versions: Vec<u32>,
    pub operations: Vec<String>,
    pub max_width: u32,
    pub max_height: u32,
    pub supports_alpha: bool,
}

impl BackendCapabilities {
    pub fn validate(&self) -> Result<(), CompatError> {
        validate_id(&self.id, "backend_id")?;
        if self.schema_versions.is_empty()
            || self.schema_versions.iter().any(|version| *version == 0)
            || self.max_width == 0
            || self.max_height == 0
            || self.operations.iter().any(|op| !valid_operation_id(op))
        {
            return Err(CompatError::InvalidField("backend_capabilities"));
        }
        Ok(())
    }

    pub fn supports_operation(&self, operation: &str) -> bool {
        self.operations.iter().any(|item| item == operation)
    }
}

fn valid_operation_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.as_bytes()[0].is_ascii_lowercase()
        // FUTR operation names intentionally use lower camelCase (for example,
        // fillRect and strokeRect), so uppercase ASCII is valid after the first byte.
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

/// A deterministic report of what a backend can and cannot represent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatibilityReport {
    pub backend_id: String,
    pub supported_operations: Vec<String>,
    pub unsupported_operations: Vec<String>,
    pub dimension_limit_exceeded: bool,
    pub schema_supported: bool,
}

impl CompatibilityReport {
    pub fn is_lossless(&self) -> bool {
        self.unsupported_operations.is_empty()
            && !self.dimension_limit_exceeded
            && self.schema_supported
    }
}

/// Compare a validated scene with a backend's declared capabilities.
pub fn assess_compatibility(
    scene: &Scene,
    backend: &BackendCapabilities,
) -> Result<CompatibilityReport, CompatError> {
    scene.validate().map_err(|error| CompatError::Scene(error.to_string()))?;
    backend.validate()?;

    let mut supported = Vec::new();
    let mut unsupported = Vec::new();
    for command in &scene.commands {
        let operation = match command {
            futr_ir::RenderCommand::Push => "push",
            futr_ir::RenderCommand::Pop => "pop",
            futr_ir::RenderCommand::Translate { .. } => "translate",
            futr_ir::RenderCommand::Scale { .. } => "scale",
            futr_ir::RenderCommand::Rotate { .. } => "rotate",
            futr_ir::RenderCommand::Clip { .. } => "clip",
            futr_ir::RenderCommand::FillRect { .. } => "fillRect",
            futr_ir::RenderCommand::StrokeRect { .. } => "strokeRect",
            futr_ir::RenderCommand::RoundRect { .. } => "roundRect",
            futr_ir::RenderCommand::Text { .. } => "text",
            futr_ir::RenderCommand::Texture { .. } => "texture",
        };
        let target = if backend.supports_operation(operation) {
            &mut supported
        } else {
            &mut unsupported
        };
        if !target.iter().any(|existing| existing == operation) {
            target.push(operation.to_owned());
        }
    }

    Ok(CompatibilityReport {
        backend_id: backend.id.clone(),
        supported_operations: supported,
        unsupported_operations: unsupported,
        dimension_limit_exceeded: scene.width > backend.max_width
            || scene.height > backend.max_height,
        schema_supported: backend.schema_versions.contains(&scene.schema),
    })
}

/// Implement this at a source-runtime boundary (Fabric, AWT, Canvas, etc.).
///
/// Adapters must capture data only; they must not pass executable code or
/// native object pointers through a capture document.
pub trait CaptureAdapter: Send + Sync {
    fn id(&self) -> &str;
    fn source(&self) -> &CaptureSource;
    fn capture(&self) -> Result<CaptureDocument, CompatError>;
}

/// Small deterministic adapter registry. Concrete integrations remain in
/// their own crates so this portable contract never depends on a source SDK.
#[derive(Default)]
pub struct CaptureAdapterRegistry {
    adapters: Vec<Box<dyn CaptureAdapter>>,
}

impl CaptureAdapterRegistry {
    pub fn new() -> Self { Self::default() }

    pub fn register<T: CaptureAdapter + 'static>(&mut self, adapter: T) -> Result<(), CompatError> {
        let id = adapter.id();
        if !valid_translator_id(id) {
            return Err(CompatError::InvalidTranslatorId(id.to_owned()));
        }
        if self.adapters.iter().any(|item| item.id() == id) {
            return Err(CompatError::DuplicateTranslator(id.to_owned()));
        }
        adapter.source().validate()?;
        self.adapters.push(Box::new(adapter));
        self.adapters.sort_by(|a, b| a.id().cmp(b.id()));
        Ok(())
    }

    pub fn adapter_ids(&self) -> Vec<&str> {
        self.adapters.iter().map(|adapter| adapter.id()).collect()
    }

    pub fn capture(&self, id: &str) -> Result<CaptureDocument, CompatError> {
        self.adapters.iter().find(|adapter| adapter.id() == id)
            .ok_or_else(|| CompatError::NoTranslator(id.to_owned()))?
            .capture()
    }
}

#[cfg(test)]
mod capability_tests {
    use super::*;
    use futr_ir::RenderCommand;

    fn backend(operations: Vec<&str>) -> BackendCapabilities {
        BackendCapabilities {
            id: "test.cpu".into(),
            schema_versions: vec![1],
            operations: operations.into_iter().map(str::to_owned).collect(),
            max_width: 1280,
            max_height: 720,
            supports_alpha: true,
        }
    }

    #[test]
    fn compatibility_report_names_losses_without_guessing() {
        let scene = Scene::new(1920, 1080, vec![
            RenderCommand::FillRect { x: 0.0, y: 0.0, width: 4.0, height: 4.0, argb: -1 },
            RenderCommand::Text { text: "hello".into(), x: 0.0, baseline_y: 12.0, font: "SansSerif".into(), size: 12.0, argb: -1 },
        ]).unwrap();
        let report = assess_compatibility(&scene, &backend(vec!["fillRect"])).unwrap();
        assert_eq!(report.supported_operations, vec!["fillRect"]);
        assert_eq!(report.unsupported_operations, vec!["text"]);
        assert!(report.dimension_limit_exceeded);
        assert!(!report.is_lossless());
    }

    #[test]
    fn schema_mismatch_is_reported_as_incompatible() {
        let scene = Scene::new(1, 1, vec![]).unwrap();
        let mut target = backend(vec![]);
        target.schema_versions = vec![2];
        let report = assess_compatibility(&scene, &target).unwrap();
        assert!(!report.schema_supported);
        assert!(!report.is_lossless());
    }
}
