# FUTR Rust workspace

This workspace contains the active FUTR implementation. The original Java alpha remains outside this directory only as a temporary behavioral reference.

## Crates

- **futr-ir** — schema-1 scene types, strict JSON decoding/encoding, dimension and command validation, and Java wire-format fixtures.
- **futr-compat** — capture source metadata, bounded capture payloads/assets, translator trait/registry, built-in IR JSON translator, unsupported-operation and diagnostic reporting.
- **futr-engine** — CPU raster backend for 2D operations, PNG output, bounded still-image decoding for PNG/JPEG/BMP/GIF/TIFF/WebP/DDS/EXR/Farbfeld/HDR/ICO/PNM/QOI/TGA, separate bounded animated-GIF frame extraction, OpenType-shaped glyph rasterization, and 3D matrix/vertex/mesh data types.
- **futr-proxy** — bounded TCP JSON-lines server/client and futr-proxy executable.
- **futr-ffi** — C ABI cdylib for a JVM or native host, with explicit memory ownership and error retrieval.
- **futr-text** — bounded Unicode Bidirectional Algorithm paragraph/run segmentation and OpenType shaping. Emits visual-order glyph IDs, UTF-8 cluster offsets, advances, offsets, and unsafe-to-break flags.
- **futr-plugin** — versioned plugin manifest, SHA-256 module integrity check, import-free Wasm translator ABI, Wasmi fuel/memory/table limits, per-call store isolation, and a plugin registry.
- **futr-cli** — command-line scene validation and rendering, capture replay inspection, Wasm package validation, and proxy ping/serve.\n- **futr-adapter-canvas** — explicit Canvas 2D JSON capture adapter implementing the shared translator trait.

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

The default bind address is loopback. Protocol v1 begins with a `hello` message that negotiates the version before commands are accepted. A non-loopback listener is refused unless all of the following are configured: `FUTR_ALLOW_REMOTE=true`, `FUTR_PROXY_TLS_CERT` (PEM certificate chain), `FUTR_PROXY_TLS_KEY` (PEM private key), and `FUTR_PROXY_TOKEN` (32–256 bytes). The server uses TLS and validates a bearer token during the hello exchange. Generate a random token, store it securely, and do not commit it.

A remote client must trust the server certificate and use its DNS name: `ProxyClient::new(address).with_tls_root_pem("proxy.example", ca_pem)?.with_token(token)`. `with_tls_root_pem` verifies the certificate chain and hostname; an untrusted or mismatched certificate fails the connection. Loopback clients may remain plain TCP. The first remote mode is TLS with server authentication and bearer-token authorization; mutual TLS, per-user identities/RBAC, token rotation, audit logs and rate limits are not yet implemented.

Set FUTR_FONT_PATH to a valid TTF/OTF file for the proxy's default SansSerif family. Library users can call FontStore::insert to register their own font bytes.

## Canvas 2D capture adapter\n\n`futr-adapter-canvas` accepts a versioned `canvas2d@1` `CaptureDocument`. Its JSON payload contains `width`, `height`, and ordered `commands`. Supported operations are `save`, `restore`, `translate`, `scale`, `rotate` (radians), `clipRect`, `fillRect`, `strokeRect`, `roundRect`, `fillText`, and normalized `drawImage` commands. Colors accept `#RRGGBB`, `#RRGGBBAA`, `rgb(r,g,b)`, and `rgba(r,g,b,a)`; font declarations use a `<size>px <family>` subset. Image draw operations must reference assets present in the capture document. The adapter bounds command count and save-stack depth, rejects unbalanced state and invalid geometry, and records unsupported operations in the `TranslationResult`. Gradients, paths, filters, compositing modes, pixel APIs, and automatic page instrumentation are not implemented. The adapter consumes explicit capture data; it does not install hooks into arbitrary browser pages.\n\n## Command-line tool

Build with `cargo build --release -p futr-cli`; the binary is `target/release/futr` (Windows produces `futr.exe`). Use `futr help` for the complete command list. Supported commands are `validate`, `render`, `inspect-replay`, `plugin-check`, `proxy-ping`, and `proxy-serve`. Rendering accepts repeated `--asset ID=PATH` and an optional `--font PATH`. The CLI checks file sizes before reading scene, replay, font, asset, manifest, and module inputs.

Remote `proxy-ping` takes a `host:port` and reads `FUTR_PROXY_CA`, `FUTR_PROXY_SERVER_NAME`, and `FUTR_PROXY_TOKEN` from the environment; it never accepts secrets in command-line arguments. Remote `proxy-serve` uses the same secure server requirements documented below.

## Wasm translator plugins

`futr-plugin` currently supports Wasm modules only. A strict manifest declares its ID, version, API/format versions, kind, lowercase SHA-256 digest, and 1..=32 supported-source selectors. Each selector specifies a `formatId` and may also restrict `formatVersion` and `platformId`. The digest detects a mismatch between a supplied manifest and module; it does not authenticate the publisher.

A plugin must export `memory`, `futr_alloc(i32) -> i32`, and `futr_translate(i32, i32) -> i64`. The returned i64 packs output pointer in the high 32 bits and output length in the low 32 bits. The host rejects all module imports, including WASI and host functions; it exposes no filesystem, network, clock, or other ambient host capabilities. Each call gets a new Wasmi store with a bounded linear-memory/table/instance budget and a finite instruction-fuel budget. Limits are 4 MiB per module, 128 MiB guest linear memory, 1024 table elements, 56 MiB input capture-replay JSON, 24 MiB output scene JSON, and 25 million fuel units by default.

`WasmTranslator` implements FUTR's existing `Translator` trait. It checks the incoming `CaptureSource` against the manifest selectors, serializes the complete `CaptureDocument` to the versioned replay JSON envelope, executes the guest module, decodes the returned bytes as UTF-8, and validates them with `Scene::from_json` before returning a `TranslationResult`. This allows it to be registered directly in `futr-compat::TranslatorRegistry`. A module that exceeds fuel traps and the call fails. These controls constrain guest execution but do not constitute an operating-system sandbox, memory ceiling for the entire FUTR process, signature verification, or protection from vulnerabilities in the runtime or host. Do not treat an unverified plugin publisher as trusted. Hot reload, a signed registry, external-process plugins, and native plugins are not implemented.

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

- The renderer is CPU-based and supports only the schema-1 2D drawing vocabulary. Static textures decode the listed image formats into RGBA under per-asset, dimension, decoded-allocation and combined-pixel bounds. `insert_encoded_as` accepts an explicit `ImageFormat` for formats such as TGA/PNM that are not reliably signature-detectable. `decode_gif_animation` separately extracts full-canvas RGBA frames (up to 120 frames and 64 MiB retained pixels); schema-1 `texture` draws still images only and does not schedule animation playback. `FrameRenderer::rasterize_svg` produces bounded static SVG output and uses registered fonts; external/data-URI image references and DTD/entity declarations are disabled.
- `futr-text` shapes a selected TTF/OTF face through HarfRust and resolves mixed LTR/RTL visual runs through `unicode-bidi`. The CPU renderer consumes the resulting glyph IDs, font-unit advances and offsets and rasterizes glyph indices through fontdue. Font fallback, line breaking, full paragraph layout, variable-axis selection, emoji/color-glyph rasterization, glyph caching and high-DPI layout are still outstanding.
- Clip regions are currently bounded to transformed rectangles; exact GPU/stencil clipping is not provided.
- Geometry types are data structures, not a 3D rendering pipeline.
- No shader translation, game-state synchronization, or automatic capture hooks for all mods. Remote proxy mode has initial TLS+token protection, but not mTLS, full RBAC, audit logging, or distributed-worker security.
- The supported dynamic plugin path is currently import-free Wasm through Wasmi. Native Rust `Translator` implementations remain trusted in-process code; external-process plugins, publisher signatures, package install/update, dependency resolution, and hot reload are not implemented.
- Fabric bridge calls native rendering; it does not automatically inject hooks into all game/mod renderers.

## Migration rule

Preserve documented scene field names and operation names. Add versioned schema changes rather than silently changing existing data. Captured payloads remain data and must never be executed as code. Do not remove the historical Java reference implementation until all required parity fixtures and integrations have been verified.
