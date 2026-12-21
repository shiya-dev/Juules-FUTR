# FUTR — Universal Translator & Renderer

FUTR is a rendering translation platform: capture supported rendering operations from a source application, translate them into a stable intermediate representation (IR), and reproduce them through compatible rendering backends.

**The active implementation is being rewritten in Rust.** The old Java alpha remains in the repository as a behavioral reference during the migration; it is not the long-term engine. The Rust workspace lives in rust/.

> **License:** FUTR is currently licensed under **PolyForm Noncommercial 1.0.0** (SPDX: PolyForm-Noncommercial-1.0.0). This is source-available software, not an OSI-approved open-source license. It permits modification and redistribution for permitted noncommercial purposes; it does not grant commercial-use rights. See LICENSE and docs/LICENSING.md. Third-party components keep their own licenses.

## Rust workspace status

| Crate | Responsibility | Current state |
|---|---|---|
| futr-ir | Versioned schema-1 scene model and JSON codec | Implemented with validation, tests and a Java wire-format fixture |
| futr-compat | Capture envelopes, translator registry, diagnostics | Implemented with size limits and tests |
| futr-engine | CPU 2D renderer, expanded raster formats, bounded GIF animation decoding, OpenType-shaped text, geometry | 2D alpha backend; no GPU or 3D pipeline yet |
| futr-proxy | Versioned TCP proxy with loopback mode and TLS+token remote mode | TLS client/server and hello negotiation implemented; conformance, mTLS and role-based access remain open |
| futr-ffi | Native C ABI for embedding the Rust renderer | Initial cdylib interface and C header implemented |
| futr-text | Unicode bidi run resolution and OpenType shaping | Initial bounded shaping API and mixed-direction tests implemented; fallback and full text layout remain open |
| futr-plugin | Wasmi guest runtime integrated with FUTR's Translator interface; source selectors, replay input, schema-validated scene output, fuel/memory limits | Import-free Wasm path and registry integration implemented; signing, package lifecycle, hot reload and non-Wasm plugin kinds remain open |
| futr-cli | Scene validation/rendering, capture replay inspection, plugin validation, proxy ping/serve | Initial stdlib-based CLI implemented; GUI inspector and richer authoring tools remain open |\n| futr-adapter-canvas | Normalizes explicit Canvas 2D capture JSON into FUTR scene IR | Initial operation subset and translator tests implemented; automatic browser instrumentation and full Canvas API coverage remain open |
| Fabric bridge | Minimal JVM entrypoint to call native Rust runtime | Not ported yet |

The Rust implementation is alpha. Its CPU renderer now consumes shaped OpenType glyph runs with Unicode bidirectional ordering. Texture decoding covers PNG, JPEG, BMP, GIF, TIFF, WebP, DDS, OpenEXR, Farbfeld, Radiance HDR, ICO, PNM, QOI and TGA; GIF frame extraction is bounded and exposed separately from static texture drawing. Static SVG rasterization is available with output-size limits, a parser depth cap, registered-font loading, and nested image/DTD references disabled. Complete typography (fallback, line breaking, paragraph layout and glyph caching) remains incomplete. It also does not yet provide full Java renderer parity, a GPU/3D backend, shader translation, or automatic hooks for every game/mod. The Wasm plugin host is a constrained in-process interpreter boundary. Plugins declare supported capture sources, receive bounded capture-replay JSON, and must return schema-validated scene JSON. It is not an OS-level sandbox or publisher-signature system.

## Build and test Rust

Install a current stable Rust toolchain (Rust 1.88 or newer), then run:

    cd rust
    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --all

Build the native library:

    cargo build --release -p futr-ffi

Run the proxy on loopback:

    cargo run -p futr-proxy -- --host 127.0.0.1 --port 18765

The proxy defaults to loopback and requires protocol-v1 hello negotiation. Remote listeners are refused unless `FUTR_ALLOW_REMOTE=true`, `FUTR_PROXY_TLS_CERT`, `FUTR_PROXY_TLS_KEY`, and `FUTR_PROXY_TOKEN` are configured. The token must be 32–256 bytes; use a randomly generated secret and keep it out of source control and logs. Remote clients must configure a trusted CA PEM and the matching certificate hostname with `ProxyClient::with_tls_root_pem`, then provide the token with `with_token`. This first secure mode is server-authenticated TLS plus a bearer token; it is not mTLS or a complete RBAC system. Text rendering needs a system font or a font registered through the library; the proxy accepts `FUTR_FONT_PATH` for an explicit TrueType/OpenType font file.

## Native embedding

The C header is at rust/crates/futr-ffi/include/futr.h. The Rust FFI exports ABI versioning, schema-1 PNG rendering, error retrieval, and explicit output-buffer release. A JVM bridge can call this native boundary in a later phase; no Java engine is being added back.

## Repository guide

- docs/RUST_MIGRATION.md — Rust migration roadmap and current limitations
- rust/README.md — Rust crates and API overview
- docs/ir-spec.md — Scene IR schema 1
- docs/architecture.md — Architecture and security boundaries
- docs/LICENSING.md — Licensing guide
- docs/CODE_REFERENCE.md — Historical Java code reference

## Design rule

FUTR is not tied to Fern, Minecraft, Bedrock, Geyser, or one graphics API. Source-specific behavior belongs in capture adapters and translators; portable rendering intent belongs in the IR; rendering belongs behind a backend contract; and delivery belongs in a separate transport.

Unsupported operations must be reported, not silently replaced with invented output.

## Migration and compatibility

The Java modules remain as a temporary reference while equivalent Rust functionality is brought up and verified. Fabric itself is a JVM environment, so a future Fabric integration will require a thin JVM entrypoint/native-call bridge; the translator, scene model, renderer, and proxy remain Rust-owned. The Java engine will not be removed until the Rust implementation has documented parity checks and usable release artifacts.
