# FUTR Rust workspace

This workspace contains the active FUTR implementation. The original Java alpha remains outside this directory only as a temporary behavioral reference.

## Crates

- **futr-ir** — schema-1 scene types, strict JSON decoding/encoding, dimension and command validation, and Java wire-format fixtures.
- **futr-compat** — capture source metadata, bounded capture payloads/assets, translator trait/registry, built-in IR JSON translator, unsupported-operation and diagnostic reporting.
- **futr-engine** — CPU raster backend for 2D operations, PNG output, texture decoding and limits, font rasterization through fontdue, and 3D matrix/vertex/mesh data types.
- **futr-proxy** — bounded TCP JSON-lines server/client and futr-proxy executable.
- **futr-ffi** — C ABI cdylib for a JVM or native host, with explicit memory ownership and error retrieval.\n- **futr-text** — bounded Unicode Bidirectional Algorithm paragraph/run segmentation and OpenType shaping. Emits visual-order glyph IDs, UTF-8 cluster offsets, advances, offsets, and unsafe-to-break flags.

## Capture adapters and backend compatibility

Source integrations implement the `CaptureAdapter` contract in `futr-compat` and register them with `CaptureAdapterRegistry`. The registry validates adapter IDs and source metadata, rejects duplicate IDs, and produces bounded capture documents. Keep Fabric, desktop UI, browser, and graphics-API SDK dependencies in their own adapter crates; never place those dependencies in `futr-ir`.

Before rendering, call `assess_compatibility(scene, backend)` with a `BackendCapabilities` declaration. The report identifies unsupported operations, unsupported schema versions, and dimension-limit failures. Treat this as a capability preflight only; pixel parity still requires golden-image tests.

## Build, test and lint

Requires Rust 1.88 or newer:

    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --all

Build the native library:

    cargo build --release -p futr-ffi

## Run the proxy

    cargo run -p futr-proxy -- --help
    cargo run -p futr-proxy -- --host 127.0.0.1 --port 18765

Protocol version 1 supports:
- ping: reports proxy availability and protocol version.
- render: accepts a schema-1 scene with optional base64 image assets and returns PNG image bytes as base64.

The default bind address is loopback. Remote binding requires FUTR_ALLOW_REMOTE=true, but the protocol still has no authentication or encryption. Never expose this alpha proxy directly to the public internet.

Set FUTR_FONT_PATH to a valid TTF/OTF file for the proxy's default SansSerif family. Library users can call FontStore::insert to register their own font bytes.

## Native C ABI

The public header is in crates/futr-ffi/include/futr.h. The ABI currently provides:
- futr_abi_version
- futr_render_png
- futr_last_error
- futr_buffer_free

A successful render allocates a PNG buffer. The host must free it using the exact pointer and length returned by futr_render_png. The FFI contains panics at the boundary and returns status codes; callers must still pass valid readable/writable pointers and obey the documented buffer ownership rules.

## Fabric/JVM bridge

The Fabric module is only the loader-specific Java entrypoint and adapter facade. It calls the Rust cdylib via Java's stable Foreign Function & Memory API. Build the native library for the target OS/architecture, then set FUTR_NATIVE_LIBRARY or -Dfutr.native.library. JVM launches must permit native FFM access with --enable-native-access=ALL-UNNAMED.

## Known limitations

- The renderer is CPU-based and supports only the schema-1 2D drawing vocabulary.
- `futr-text` shapes a selected TTF/OTF face through HarfRust and resolves mixed LTR/RTL visual runs through `unicode-bidi`. It returns font-unit glyph positions and source byte clusters. The existing CPU renderer does not yet consume these shaped runs. Font fallback, line breaking, paragraph layout, variable-axis selection, emoji/color-glyph rasterization, and glyph caching are still outstanding.
- Clip regions are currently bounded to transformed rectangles; exact GPU/stencil clipping is not provided.
- Geometry types are data structures, not a 3D rendering pipeline.
- No shader translation, game-state synchronization, automatic capture hooks for all mods, or secure remote streaming.
- Rust translator registration is in-process native Rust API registration. Dynamic plugin loading and sandboxing are not implemented.
- Fabric bridge calls native rendering; it does not automatically inject hooks into all game/mod renderers.

## Migration rule

Preserve documented scene field names and operation names. Add versioned schema changes rather than silently changing existing data. Captured payloads remain data and must never be executed as code. Do not remove the historical Java reference implementation until all required parity fixtures and integrations have been verified.
