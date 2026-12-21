# FUTR architecture

## 1. Core boundaries

FUTR separates capture, translation, portable scene representation, rendering, and delivery. The portable core is Rust and has no dependency on Minecraft or Fabric types.

The intended flow is:

    source runtime
       -> capture adapter
       -> bounded CaptureDocument
       -> TranslatorRegistry
       -> Scene IR
       -> FrameRenderer
       -> PNG / proxy / native host

Source-specific behavior belongs in capture adapters and translators. The IR must remain portable. Rendering backends own backend-specific drawing. Transport and native embedding must not change scene semantics.

## 2. Rust crates

| Crate | Responsibility |
|---|---|
| `futr-ir` | Schema-1 scene model, strict JSON codec, validation |
| `futr-compat` | Capture metadata, bounded capture payload/assets, translator trait and registry |
| `futr-engine` | CPU 2D renderer, font/texture stores, bounded raster decoders and GIF frame extraction, PNG output, geometry data types |
| `futr-proxy` | Local-first TCP JSON-lines server/client |
| `futr-ffi` | C ABI for native hosts and the JVM bridge |
| `futr-text` | Unicode bidi run segmentation and OpenType glyph shaping |
| `futr-plugin` | Bounded import-free Wasm translator runtime and registry |
| `futr-cli` | Command-line scene/replay/plugin tooling and proxy client/server entry points |\n| `futr-adapter-canvas` | Canvas 2D capture JSON to schema-1 FUTR scene translator |

The crates are deliberately separated so an application may depend on the IR, translation layer, renderer, transport, or FFI independently.

## 3. Translator contract

A Rust translator implements `futr_compat::Translator`. It provides a stable ID, optional priority, source matching, and a method that converts a bounded `CaptureDocument` into a `TranslationResult`.

The registry orders providers by descending priority and then stable ID. Duplicate IDs are rejected. A translator must report unsupported operations and diagnostic messages instead of silently omitting features.

The `futr-plugin` crate adds a Wasm-only host using Wasmi and implements the existing `futr_compat::Translator` contract. A strict manifest declares plugin identity/version, API and manifest versions, module SHA-256, and supported capture-source selectors. The ABI requires exported linear memory, `futr_alloc(i32) -> i32`, and `futr_translate(i32, i32) -> i64`; the result packs output pointer in the high 32 bits and length in the low 32 bits. The host rejects every import, including WASI, and provides no filesystem, network, clock, or ambient host functions. Each invocation receives a fresh Store with finite instruction fuel and explicit memory/table/instance limits. The input is a bounded `CaptureDocument` replay JSON envelope; output is accepted only after UTF-8 decoding and schema-1 scene validation.

The manifest binds the exact module bytes with a SHA-256 digest. This is an integrity check, not proof of publisher identity or a digital signature. Default bounds are 4 MiB module size, 128 MiB guest linear memory, 1024 table elements, 56 MiB replay input, 24 MiB scene output, and 25 million fuel units. These are runtime-level resource and capability restrictions, not an OS-level sandbox or a guarantee against Wasmi/host vulnerabilities. Native and external-process plugins, publisher signing, permissions beyond the no-import policy, dependency resolution, package install/update, lifecycle management and hot reload are not yet implemented. In-process Rust `Translator` implementations remain trusted native code.

## 4. Capture documents and trust boundaries

`CaptureDocument` carries:
- `CaptureSource`: source format/version, platform/version, optional loader/version, optional mod/version.
- Opaque source payload bytes.
- Named binary assets.

The current limits are 24 MiB payload, 128 assets, 4 MiB per asset, and 16 MiB combined asset bytes. The document validates fields and owns its buffers. These are input bounds, not a sandbox for translator code.

Captured payloads are data. FUTR never loads arbitrary class files, Rust binaries, or payload bytes as executable code.

## 5. Scene IR

Schema 1 is a versioned 2D command stream: state push/pop, transform, clip, rectangles, text, and textures. The field names are kept compatible with the original Java alpha, including `lineWidth`, `baselineY`, and texture field `asset`.

Adding a new operation requires an IR schema update, strict codec behavior, renderer implementation, and compatibility tests. 3D rendering state must be explicit and versioned rather than hidden in arbitrary serialized objects.

## 6. Rendering engine

The current engine is a CPU raster backend. It validates commands and scene limits, maintains a bounded state stack, applies 2D transforms/clipping, draws shapes/textures, and writes PNG. Static texture decoding is enabled for PNG, JPEG, BMP, GIF, TIFF, WebP, DDS, OpenEXR, Farbfeld, Radiance HDR, ICO, PNM, QOI, and TGA, under encoded-byte, dimension, allocation and aggregate-pixel limits. `TextureStore::insert_encoded_as` lets callers specify formats such as TGA and PNM that do not have reliable signatures. AVIF decoding is not enabled in the default portable build. Static SVG rasterization uses resvg/usvg, caps input/output dimensions and parser depth, imports fonts registered with FUTR, and rejects DTD/entity declarations while disabling nested external and data-URI image references.

`futr-text` resolves Unicode bidi runs and shapes each visual run with HarfRust's OpenType shaper. It returns glyph IDs, source UTF-8 clusters, advances, offsets, and unsafe-to-break flags in font units. `FrameRenderer` now consumes the shaped runs and rasterizes the returned glyph indices through fontdue. It currently uses one selected font per shape request. Font fallback, line breaking, full paragraph layout, variable-font axis selection, color emoji, glyph atlas caching, and high-DPI layout integration remain incomplete. Clip rotation is represented through a transformed rectangular bounding region and is not equivalent to a stencil/GPU clip. `decode_gif_animation` extracts up to 120 fully composited RGBA frames and retains exact millisecond delay ratios, with a 64 MiB aggregate frame-memory ceiling. It is an asset decoder only: schema-1 `texture` operations remain static and the engine does not yet schedule animation playback. SVG support is also static; scripts and SVG animation are not executed. Geometry types are a data foundation, not a working 3D renderer.

The architecture leaves room for additional backends (GPU, game-specific, or remote) without placing those dependencies in `futr-ir`.

## 7. Proxy and native embedding

The TCP proxy supports protocol-v1 `hello`, `ping`, and `render`. The hello exchange negotiates a common protocol version before accepting commands. Loopback remains the default and may use plain TCP. Non-loopback listeners require `FUTR_ALLOW_REMOTE=true`, a PEM certificate chain (`FUTR_PROXY_TLS_CERT`), a PEM private key (`FUTR_PROXY_TLS_KEY`), and a 32–256-byte `FUTR_PROXY_TOKEN`. Remote clients must validate the server certificate using a trusted CA and hostname through `ProxyClient::with_tls_root_pem`, then send the bearer token. Request/asset sizes and active connections remain bounded. This is TLS with server authentication and a bearer token, not mTLS or full user/role authorization. Token rotation, audit logs, rate limiting, distributed jobs, and a binary asset protocol remain future work.

The C ABI provides version detection, schema-1 PNG rendering, thread-local error retrieval, and explicit native buffer release. Its memory ownership contract is documented in `rust/crates/futr-ffi/include/futr.h`.

## 8. Fabric/JVM bridge

Fabric loads JVM entrypoints, not Rust libraries directly. The Fabric module therefore contains only the Java entrypoint, capture facade, and Java Foreign Function & Memory API call boundary. The renderer and scene validation remain in Rust.

Run the JVM with `--enable-native-access=ALL-UNNAMED` and provide the matching native `futr_ffi` library. This is a thin native bridge, not automatic capture of all Minecraft or mod rendering. Each game/loader integration still needs explicit capture hooks.

## 9. Compatibility and security limits

- A Rust rewrite does not make arbitrary Java mod bytecode executable in Rust.
- Remote proxy mode uses TLS and a bearer token, but has no mutual TLS, per-user RBAC, token rotation, audit logging, or distributed-worker security.
- Wasm translators run in a bounded, import-free Wasmi interpreter, but this is not an OS-level sandbox. Native Rust translators remain trusted in-process code; plugin publisher signatures and package lifecycle controls are not implemented.
- The 2D renderer is not a full Java2D, OpenGL, Vulkan, or DirectX replacement.
- 3D geometry types do not imply 3D rendering.
- Unsupported source operations must be explicitly reported.

## 10. Testing strategy

- IR schema and Java wire-format fixtures.
- Translator selection, source bounds, asset bounds, and diagnostic tests.
- Pixel-level renderer, texture decoding, and PNG tests.
- Proxy protocol negotiation, TLS certificate validation, bearer-token authentication, size limits, and end-to-end TCP/TLS tests.
- FFI ownership, error retrieval, and PNG tests.
- Fabric/JVM native bridge smoke tests.
- Golden images from real sources before claiming rendering parity.
