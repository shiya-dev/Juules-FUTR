# Developing a FUTR translator (Rust)

A translator is trusted Rust code that converts one source capture format into FUTR's portable scene IR. Keep source-specific code out of `futr-ir`; implement it against `futr-compat`.

## 1. Implement the trait

Add `futr-compat` and `futr-ir` to your Rust application's dependencies, then implement:

```rust
use futr_compat::{
    CaptureDocument, CaptureSource, CompatError, TranslationResult, Translator,
};
use futr_ir::{RenderCommand, Scene};

pub struct ExampleTranslator;

impl Translator for ExampleTranslator {
    fn id(&self) -> &str {
        "example.render-trace"
    }

    fn priority(&self) -> i32 {
        50
    }

    fn supports(&self, source: &CaptureSource) -> bool {
        source.format_id == "example-trace" && source.format_version == "1"
    }

    fn translate(
        &self,
        document: &CaptureDocument,
    ) -> Result<TranslationResult, CompatError> {
        // Decode document.payload() using your documented, versioned format.
        // This minimal example emits a single FUTR scene.
        let scene = Scene::new(
            320,
            180,
            vec![RenderCommand::FillRect {
                x: 0.0,
                y: 0.0,
                width: 320.0,
                height: 180.0,
                argb: -1,
            }],
        )
        .map_err(|error| CompatError::Scene(error.to_string()))?;

        TranslationResult::new(scene, Vec::new(), Vec::new())
    }
}
```

Translator IDs must be unique lowercase identifiers with letters, digits, period, underscore, or hyphen; the first character must be a lowercase letter or digit. Higher priority translators are considered first; ties are resolved by translator ID.

## 2. Register and invoke

```rust
use std::collections::BTreeMap;
use futr_compat::{CaptureDocument, CaptureSource, TranslatorRegistry};

let mut registry = TranslatorRegistry::with_builtin();
registry.register(ExampleTranslator)?;

let source = CaptureSource::new("example-trace", "1", "example-app")?;
let document = CaptureDocument::new(source, vec![/* bounded payload bytes */ 0], BTreeMap::new())?;
let translated = registry.translate(&document)?;
assert!(translated.is_complete());
```

The built-in translator handles documents whose payload is already schema-1 FUTR scene JSON and whose source is `futr-ir-json` version `1`.

## 3. Capture document limits

The current API enforces:
- Payload: 1 byte to 24 MiB.
- Assets: at most 128.
- Each asset: 1 byte to 4 MiB.
- Combined asset bytes: at most 16 MiB.
- Asset IDs: 1 to 128 bytes.

The document owns its byte buffers. Do not serialize raw pointers, native game objects, executable bytecode, Rust binaries, or Java class instances into the payload. Use a documented, versioned data format with explicit operation names and bounded fields.

## 4. Report partial compatibility

A translator may produce a useful partial scene, but it must list every operation it cannot represent in `TranslationResult.unsupported_operations`. Add diagnostic messages for lossy mappings, missing resources, approximated fonts, and source-runtime assumptions.

An empty unsupported-operation list means the translator believes every operation in the capture document was represented in the scene. It does not guarantee that every renderer displays the scene identically.

## 5. Plugin loading and trust

Rust translators are registered in-process through the `TranslatorRegistry` API. Dynamic library plugin discovery and sandboxing are not implemented. These extensions execute with the host process's permissions; install only trusted translator code.

For a remote or multi-tenant service, keep untrusted source payloads behind strict size validation and do not load arbitrary native plugins from untrusted users.
