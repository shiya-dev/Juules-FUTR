//! Bounded WebAssembly plugin execution for FUTR.
//!
//! FUTR plugins use a deliberately small, import-free ABI:
//! - export linear memory as `memory`;
//! - export `futr_alloc(i32) -> i32` to reserve input space;
//! - export `futr_translate(i32, i32) -> i64` to transform input bytes;
//! - return `(output_pointer << 32) | output_length` from `futr_translate`.
//!
//! The host exposes no WASI, filesystem, network, clocks, or host functions.
//! Every invocation receives a fresh Wasmi store with an instruction-fuel
//! budget and linear-memory/table/instance limits. This is an execution
//! boundary, not an operating-system sandbox or a guarantee against every
//! possible runtime vulnerability.

use futr_compat::{CaptureDocument, CaptureSource, CompatError, TranslationResult, Translator};
use futr_ir::Scene;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fmt;
use wasmi::{
    CompilationMode, Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, TrapCode,
};

pub const PLUGIN_FORMAT_VERSION: u32 = 1;
pub const PLUGIN_API_VERSION: u32 = 1;
pub const WASM_ABI_VERSION: u32 = 1;
pub const MAX_MANIFEST_BYTES: usize = 16 * 1024;
pub const MAX_MODULE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_INPUT_BYTES: usize = 56 * 1024 * 1024;
pub const MAX_OUTPUT_BYTES: usize = 24 * 1024 * 1024;
pub const DEFAULT_MEMORY_BYTES: usize = 128 * 1024 * 1024;
pub const DEFAULT_TABLE_ELEMENTS: usize = 1024;
pub const DEFAULT_FUEL: u64 = 25_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginKind {
    Wasm,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginManifest {
    pub format_version: u32,
    pub api_version: u32,
    pub id: String,
    pub version: String,
    pub kind: PluginKind,
    /// SHA-256 digest of the exact WebAssembly module bytes, lowercase hex.
    pub sha256: String,
    /// Source formats this plugin accepts.
    pub supported_sources: Vec<PluginSourceSelector>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginSourceSelector {
    pub format_id: String,
    #[serde(default)]
    pub format_version: Option<String>,
    #[serde(default)]
    pub platform_id: Option<String>,
}

impl PluginSourceSelector {
    fn validate(&self) -> Result<(), PluginError> {
        if !valid_source_id(&self.format_id) {
            return Err(PluginError::Manifest("source format_id is invalid".into()));
        }
        if self.format_version.as_ref().is_some_and(|value| value.is_empty() || value.len() > 64) {
            return Err(PluginError::Manifest("source format_version must be 1..=64 bytes when supplied".into()));
        }
        if self.platform_id.as_ref().is_some_and(|value| !valid_source_id(value)) {
            return Err(PluginError::Manifest("source platform_id is invalid".into()));
        }
        Ok(())
    }

    fn matches(&self, source: &CaptureSource) -> bool {
        self.format_id == source.format_id
            && self.format_version.as_ref().is_none_or(|value| value == &source.format_version)
            && self.platform_id.as_ref().is_none_or(|value| value == &source.platform_id)
    }
}

impl PluginManifest {
    pub fn parse(json: &str) -> Result<Self, PluginError> {
        if json.len() > MAX_MANIFEST_BYTES {
            return Err(PluginError::ManifestTooLarge(json.len()));
        }
        let manifest: Self =
            serde_json::from_str(json).map_err(|error| PluginError::Manifest(error.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<(), PluginError> {
        if self.format_version != PLUGIN_FORMAT_VERSION {
            return Err(PluginError::UnsupportedFormat(self.format_version));
        }
        if self.api_version != PLUGIN_API_VERSION {
            return Err(PluginError::UnsupportedApi(self.api_version));
        }
        if !valid_plugin_id(&self.id) {
            return Err(PluginError::Manifest("plugin id must be 1..=64 lowercase ASCII letters, digits or single hyphens, beginning with a letter".into()));
        }
        if self.supported_sources.is_empty() || self.supported_sources.len() > 32 {
            return Err(PluginError::Manifest("supported_sources must contain 1..=32 selectors".into()));
        }
        for selector in &self.supported_sources {
            selector.validate()?;
        }
        if self.version.is_empty()
            || self.version.len() > 64
            || !self.version.is_ascii()
            || self.version.chars().any(char::is_whitespace)
        {
            return Err(PluginError::Manifest(
                "plugin version must be a non-empty ASCII token of at most 64 bytes".into(),
            ));
        }
        if self.sha256.len() != 64
            || !self
                .sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(PluginError::Manifest(
                "sha256 must contain 64 lowercase hexadecimal characters".into(),
            ));
        }
        Ok(())
    }
}

fn valid_plugin_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 64 || !id.is_ascii() {
        return false;
    }
    let mut previous_hyphen = false;
    for (index, byte) in id.bytes().enumerate() {
        let valid = byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        if !valid || (index == 0 && !byte.is_ascii_lowercase()) {
            return false;
        }
        if byte == b'-' && previous_hyphen {
            return false;
        }
        previous_hyphen = byte == b'-';
    }
    !previous_hyphen
}

fn valid_source_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.is_ascii()
        && value.as_bytes()[0].is_ascii_lowercase()
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginLimits {
    pub max_module_bytes: usize,
    pub max_memory_bytes: usize,
    pub max_table_elements: usize,
    pub max_input_bytes: usize,
    pub max_output_bytes: usize,
    pub fuel: u64,
}

impl Default for PluginLimits {
    fn default() -> Self {
        Self {
            max_module_bytes: MAX_MODULE_BYTES,
            max_memory_bytes: DEFAULT_MEMORY_BYTES,
            max_table_elements: DEFAULT_TABLE_ELEMENTS,
            max_input_bytes: MAX_INPUT_BYTES,
            max_output_bytes: MAX_OUTPUT_BYTES,
            fuel: DEFAULT_FUEL,
        }
    }
}

impl PluginLimits {
    pub fn validate(self) -> Result<Self, PluginError> {
        if self.max_module_bytes == 0 || self.max_module_bytes > MAX_MODULE_BYTES {
            return Err(PluginError::InvalidLimits("module byte limit must be within 1..=4 MiB"));
        }
        if self.max_memory_bytes < 64 * 1024 || self.max_memory_bytes > DEFAULT_MEMORY_BYTES {
            return Err(PluginError::InvalidLimits("memory limit must be within 64 KiB..=128 MiB"));
        }
        if self.max_table_elements > DEFAULT_TABLE_ELEMENTS {
            return Err(PluginError::InvalidLimits("table element limit cannot exceed 1024"));
        }
        if self.max_input_bytes == 0 || self.max_input_bytes > MAX_INPUT_BYTES {
            return Err(PluginError::InvalidLimits("input byte limit must be within 1..=56 MiB"));
        }
        if self.max_output_bytes == 0 || self.max_output_bytes > MAX_OUTPUT_BYTES {
            return Err(PluginError::InvalidLimits("output byte limit must be within 1..=24 MiB"));
        }
        if self.fuel == 0 || self.fuel > DEFAULT_FUEL {
            return Err(PluginError::InvalidLimits("fuel budget must be within 1..=25,000,000"));
        }
        Ok(self)
    }
}

#[derive(Debug)]
pub enum PluginError {
    ManifestTooLarge(usize),
    Manifest(String),
    UnsupportedFormat(u32),
    UnsupportedApi(u32),
    ModuleTooLarge(usize),
    ModuleHashMismatch,
    InvalidLimits(&'static str),
    Module(String),
    ImportsNotAllowed,
    MissingExport(&'static str),
    InputTooLarge(usize),
    OutputTooLarge(usize),
    AllocationFailed,
    Memory(String),
    Execution(String),
    FuelExhausted,
    DuplicatePlugin(String),
    PluginNotFound(String),
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ManifestTooLarge(size) => write!(f, "plugin manifest exceeds {MAX_MANIFEST_BYTES} bytes: {size}"),
            Self::Manifest(message) => write!(f, "invalid plugin manifest: {message}"),
            Self::UnsupportedFormat(version) => write!(f, "unsupported plugin manifest format: {version}"),
            Self::UnsupportedApi(version) => write!(f, "unsupported FUTR plugin API: {version}"),
            Self::ModuleTooLarge(size) => write!(f, "WebAssembly module exceeds configured size: {size}"),
            Self::ModuleHashMismatch => write!(f, "WebAssembly module SHA-256 does not match manifest"),
            Self::InvalidLimits(message) => write!(f, "invalid plugin limits: {message}"),
            Self::Module(message) => write!(f, "invalid WebAssembly module: {message}"),
            Self::ImportsNotAllowed => write!(f, "Wasm plugins must not import host or WASI functions, memories or tables"),
            Self::MissingExport(name) => write!(f, "Wasm plugin is missing required export: {name}"),
            Self::InputTooLarge(size) => write!(f, "plugin input exceeds configured limit: {size}"),
            Self::OutputTooLarge(size) => write!(f, "plugin output exceeds configured limit: {size}"),
            Self::AllocationFailed => write!(f, "plugin input allocator returned an invalid or inaccessible range"),
            Self::Memory(message) => write!(f, "plugin memory error: {message}"),
            Self::Execution(message) => write!(f, "plugin execution failed: {message}"),
            Self::FuelExhausted => write!(f, "plugin exhausted its instruction-fuel budget"),
            Self::DuplicatePlugin(id) => write!(f, "plugin already registered: {id}"),
            Self::PluginNotFound(id) => write!(f, "plugin not found: {id}"),
        }
    }
}
impl std::error::Error for PluginError {}

fn map_execution_error(error: wasmi::Error) -> PluginError {
    if error.as_trap_code() == Some(TrapCode::OutOfFuel) {
        PluginError::FuelExhausted
    } else {
        PluginError::Execution(error.to_string())
    }
}

struct HostState {
    limits: StoreLimits,
}

pub struct WasmTranslator {
    manifest: PluginManifest,
    engine: Engine,
    module: Module,
    limits: PluginLimits,
}

impl WasmTranslator {
    pub fn load(
        manifest_json: &str,
        wasm_bytes: &[u8],
        limits: PluginLimits,
    ) -> Result<Self, PluginError> {
        let limits = limits.validate()?;
        let manifest = PluginManifest::parse(manifest_json)?;
        if wasm_bytes.len() > limits.max_module_bytes {
            return Err(PluginError::ModuleTooLarge(wasm_bytes.len()));
        }
        if sha256_hex(wasm_bytes) != manifest.sha256 {
            return Err(PluginError::ModuleHashMismatch);
        }

        let mut config = Config::default();
        config.consume_fuel(true);
        config.compilation_mode(CompilationMode::Eager);
        config.allow_start_fn(false);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, wasm_bytes)
            .map_err(|error| PluginError::Module(error.to_string()))?;
        if module.imports().next().is_some() {
            return Err(PluginError::ImportsNotAllowed);
        }

        // Reject malformed plugin ABIs before registering a module.
        let has_memory = module.get_export("memory").is_some();
        let has_alloc = module.get_export("futr_alloc").is_some();
        let has_translate = module.get_export("futr_translate").is_some();
        if !has_memory {
            return Err(PluginError::MissingExport("memory"));
        }
        if !has_alloc {
            return Err(PluginError::MissingExport("futr_alloc"));
        }
        if !has_translate {
            return Err(PluginError::MissingExport("futr_translate"));
        }

        Ok(Self {
            manifest,
            engine,
            module,
            limits,
        })
    }

    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    /// Run one isolated translation invocation. Each call receives a new
    /// Wasmi store, so mutable guest memory and consumed fuel are not shared.
    pub fn execute(&self, input: &[u8]) -> Result<Vec<u8>, PluginError> {
        if input.len() > self.limits.max_input_bytes {
            return Err(PluginError::InputTooLarge(input.len()));
        }
        let store_limits = StoreLimitsBuilder::new()
            .memory_size(self.limits.max_memory_bytes)
            .table_elements(self.limits.max_table_elements)
            .instances(1)
            .tables(1)
            .memories(1)
            .build();
        let mut store = Store::new(&self.engine, HostState { limits: store_limits });
        store.limiter(|state| &mut state.limits);
        let linker = Linker::<HostState>::new(&self.engine);
        let instance = linker
            .instantiate_and_start(&mut store, &self.module)
            .map_err(|error| PluginError::Execution(error.to_string()))?;
        let memory = instance
            .get_export(&store, "memory")
            .and_then(|export| export.into_memory())
            .ok_or(PluginError::MissingExport("memory"))?;
        let allocator = instance
            .get_typed_func::<i32, i32>(&store, "futr_alloc")
            .map_err(|_| PluginError::MissingExport("futr_alloc"))?;
        let translate = instance
            .get_typed_func::<(i32, i32), i64>(&store, "futr_translate")
            .map_err(|_| PluginError::MissingExport("futr_translate"))?;

        store
            .set_fuel(self.limits.fuel)
            .map_err(|error| PluginError::Execution(error.to_string()))?;
        let input_len = i32::try_from(input.len()).map_err(|_| PluginError::InputTooLarge(input.len()))?;
        let input_ptr = allocator
            .call(&mut store, input_len)
            .map_err(map_execution_error)?;
        let input_offset = usize::try_from(input_ptr).map_err(|_| PluginError::AllocationFailed)?;
        let input_end = input_offset.checked_add(input.len()).ok_or(PluginError::AllocationFailed)?;
        if input_ptr < 0 || input_end > memory.data_size(&store) {
            return Err(PluginError::AllocationFailed);
        }
        memory
            .write(&mut store, input_offset, input)
            .map_err(|error| PluginError::Memory(error.to_string()))?;

        let packed = translate
            .call(&mut store, (input_ptr, input_len))
            .map_err(map_execution_error)? as u64;
        let output_ptr = (packed >> 32) as u32 as usize;
        let output_len = packed as u32 as usize;
        if output_len > self.limits.max_output_bytes {
            return Err(PluginError::OutputTooLarge(output_len));
        }
        let output_end = output_ptr.checked_add(output_len).ok_or(PluginError::AllocationFailed)?;
        if output_end > memory.data_size(&store) {
            return Err(PluginError::Memory("plugin returned an output range outside linear memory".into()));
        }
        let mut output = vec![0; output_len];
        if output_len != 0 {
            memory
                .read(&store, output_ptr, &mut output)
                .map_err(|error| PluginError::Memory(error.to_string()))?;
        }
        Ok(output)
    }
}

impl Translator for WasmTranslator {
    fn id(&self) -> &str {
        &self.manifest.id
    }

    fn priority(&self) -> i32 {
        0
    }

    fn supports(&self, source: &CaptureSource) -> bool {
        self.manifest.supported_sources.iter().any(|selector| selector.matches(source))
    }

    fn translate(&self, document: &CaptureDocument) -> Result<TranslationResult, CompatError> {
        if !self.supports(&document.source) {
            return Err(CompatError::TranslatorFailed(format!(
                "Wasm translator {} does not support source format {}",
                self.manifest.id, document.source.format_id
            )));
        }
        let replay = document
            .to_replay_json()
            .map_err(|error| CompatError::TranslatorFailed(error.to_string()))?;
        let output = self
            .execute(replay.as_bytes())
            .map_err(|error| CompatError::TranslatorFailed(error.to_string()))?;
        let scene_json = std::str::from_utf8(&output)
            .map_err(|error| CompatError::Scene(format!("Wasm translator output is not UTF-8: {error}")))?;
        let scene = Scene::from_json(scene_json)
            .map_err(|error| CompatError::Scene(error.to_string()))?;
        TranslationResult::new(scene, Vec::new(), Vec::new())
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut encoded = String::with_capacity(64);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in digest {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

#[derive(Default)]
pub struct WasmPluginRegistry {
    plugins: HashMap<String, WasmTranslator>,
}

impl WasmPluginRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, plugin: WasmTranslator) -> Result<(), PluginError> {
        let id = plugin.manifest.id.clone();
        if self.plugins.contains_key(&id) {
            return Err(PluginError::DuplicatePlugin(id));
        }
        self.plugins.insert(id, plugin);
        Ok(())
    }

    pub fn unregister(&mut self, id: &str) -> Result<WasmTranslator, PluginError> {
        self.plugins
            .remove(id)
            .ok_or_else(|| PluginError::PluginNotFound(id.to_owned()))
    }

    pub fn get(&self, id: &str) -> Option<&WasmTranslator> {
        self.plugins.get(id)
    }

    pub fn ids(&self) -> Vec<&str> {
        let mut ids: Vec<_> = self.plugins.keys().map(String::as_str).collect();
        ids.sort_unstable();
        ids
    }

    pub fn translate(&self, id: &str, input: &[u8]) -> Result<Vec<u8>, PluginError> {
        self.get(id)
            .ok_or_else(|| PluginError::PluginNotFound(id.to_owned()))?
            .execute(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT_ABI_WAT: &str = r#"
        (module
            (memory (export "memory") 1 1)
            (func (export "futr_alloc") (param i32) (result i32)
                (i32.const 1024))
            (func (export "futr_translate") (param i32 i32) (result i64)
                (i64.const 8796093022213))
            (data (i32.const 2048) "hello")
        )
    "#;

    fn fixture(wat_source: &str) -> (String, Vec<u8>) {
        let wasm = wat::parse_str(wat_source).unwrap();
        let digest = sha256_hex(&wasm);
        let manifest = PluginManifest {
            format_version: PLUGIN_FORMAT_VERSION,
            api_version: PLUGIN_API_VERSION,
            id: "example-translator".into(),
            version: "1.0.0".into(),
            kind: PluginKind::Wasm,
            sha256: digest,
            supported_sources: vec![PluginSourceSelector {
                format_id: "example.capture".into(),
                format_version: Some("1".into()),
                platform_id: None,
            }],
        };
        (serde_json::to_string(&manifest).unwrap(), wasm)
    }

    #[test]
    fn executes_import_free_translator_and_returns_bounded_output() {
        let (manifest, wasm) = fixture(OUTPUT_ABI_WAT);
        let plugin = WasmTranslator::load(&manifest, &wasm, PluginLimits::default()).unwrap();
        assert_eq!(plugin.execute(b"capture-json").unwrap(), b"hello");
        assert_eq!(plugin.manifest().id, "example-translator");
    }

    #[test]
    fn registers_as_a_futr_translator_and_returns_validated_scene_ir() {
        let scene_json = r#"{"schema":1,"width":1,"height":1,"commands":[]}"#;
        let escaped_data = scene_json
            .bytes()
            .map(|byte| format!("\\{:02x}", byte))
            .collect::<String>();
        let packed_result = (2048u64 << 32) | scene_json.len() as u64;
        let module_source = format!(
            r#"(module
                (memory (export "memory") 1 1)
                (func (export "futr_alloc") (param i32) (result i32) (i32.const 1024))
                (func (export "futr_translate") (param i32 i32) (result i64)
                    (i64.const {packed_result}))
                (data (i32.const 2048) "{escaped_data}")
            )"#
        );
        let (manifest, wasm) = fixture(&module_source);
        let plugin = WasmTranslator::load(&manifest, &wasm, PluginLimits::default()).unwrap();

        let document = CaptureDocument::new(
            CaptureSource::new("example.capture", "1", "testplatform").unwrap(),
            b"captured-source-data".to_vec(),
            std::collections::BTreeMap::new(),
        )
        .unwrap();
        let mut registry = futr_compat::TranslatorRegistry::new();
        registry.register(plugin).unwrap();
        let result = registry.translate(&document).unwrap();

        assert_eq!(result.scene.schema, 1);
        assert_eq!(result.scene.width, 1);
        assert_eq!(result.scene.height, 1);
        assert!(result.is_complete());
    }

    #[test]
    fn rejects_modules_that_import_host_capabilities() {
        let wat = r#"
            (module
                (import "wasi_snapshot_preview1" "fd_write"
                    (func $write (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "futr_alloc") (param i32) (result i32) (i32.const 8))
                (func (export "futr_translate") (param i32 i32) (result i64) (i64.const 0))
            )
        "#;
        let (manifest, wasm) = fixture(wat);
        assert!(matches!(
            WasmTranslator::load(&manifest, &wasm, PluginLimits::default()),
            Err(PluginError::ImportsNotAllowed)
        ));
    }

    #[test]
    fn rejects_bad_module_digest_and_unsupported_manifest() {
        let (manifest, wasm) = fixture(OUTPUT_ABI_WAT);
        let altered = manifest.replace(&sha256_hex(&wasm), &"0".repeat(64));
        assert!(matches!(
            WasmTranslator::load(&altered, &wasm, PluginLimits::default()),
            Err(PluginError::ModuleHashMismatch)
        ));

        let wrong_api = manifest.replace("\"apiVersion\":1", "\"apiVersion\":99");
        assert!(matches!(
            PluginManifest::parse(&wrong_api),
            Err(PluginError::UnsupportedApi(99))
        ));
    }

    #[test]
    fn rejects_unbounded_input_and_invalid_limits() {
        let (manifest, wasm) = fixture(OUTPUT_ABI_WAT);
        let limits = PluginLimits { max_input_bytes: 4, ..PluginLimits::default() };
        let plugin = WasmTranslator::load(&manifest, &wasm, limits).unwrap();
        assert!(matches!(
            plugin.execute(b"12345"),
            Err(PluginError::InputTooLarge(5))
        ));
        let invalid = PluginLimits { fuel: 0, ..PluginLimits::default() };
        assert!(matches!(
            WasmTranslator::load(&manifest, &wasm, invalid),
            Err(PluginError::InvalidLimits(_))
        ));
    }

    #[test]
    fn rejects_guest_execution_that_exhausts_fuel() {
        let arithmetic = "(i32.const 1) (i32.const 2) (i32.add) (drop)".repeat(256);
        let module_source = format!(
            "(module
                (memory (export \"memory\") 1 1)
                (func (export \"futr_alloc\") (param i32) (result i32) (i32.const 8))
                (func (export \"futr_translate\") (param i32 i32) (result i64)
                    {arithmetic}
                    (i64.const 0))
            )"
        );
        let (manifest, wasm) = fixture(&module_source);
        let limits = PluginLimits { fuel: 32, ..PluginLimits::default() };
        let plugin = WasmTranslator::load(&manifest, &wasm, limits).unwrap();
        assert!(matches!(
            plugin.execute(b"x"),
            Err(PluginError::FuelExhausted)
        ));
    }

    #[test]
    fn registry_rejects_duplicate_ids_and_supports_unload() {
        let (manifest, wasm) = fixture(OUTPUT_ABI_WAT);
        let first = WasmTranslator::load(&manifest, &wasm, PluginLimits::default()).unwrap();
        let second = WasmTranslator::load(&manifest, &wasm, PluginLimits::default()).unwrap();
        let mut registry = WasmPluginRegistry::new();
        registry.register(first).unwrap();
        assert!(matches!(
            registry.register(second),
            Err(PluginError::DuplicatePlugin(_))
        ));
        assert_eq!(registry.ids(), vec!["example-translator"]);
        registry.unregister("example-translator").unwrap();
        assert!(registry.ids().is_empty());
    }
}
