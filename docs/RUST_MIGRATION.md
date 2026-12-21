# FUTR Rust migration

FUTR is being rewritten as a Rust-first rendering translation platform. The migration is incremental; the old Java alpha remains in the repository as a temporary behavioral reference. It is not the long-term engine.

## Implemented Rust workspace

| Crate | Implemented functionality | Main gaps |
|---|---|---|
| futr-ir | Schema-1 scene model, JSON encode/decode, all documented operation variants, validation, Java wire-format fixture | Broader golden image and edge-case fixtures |
| futr-compat | CaptureSource metadata, bounded CaptureDocument, 24 MiB payload/128 assets/4 MiB per asset/16 MiB total limits, translator trait/registry, built-in IR JSON translator, diagnostics | Dynamic plugin loading, stronger compatibility matrix |
| futr-engine | 2D CPU renderer, PNG output, transforms, clips, textures, bounded image decode, glyph rasterization, matrix/vertex/mesh foundation | Full font shaping, exact rendering parity, GPU/3D backends, shader/material pipeline |
| futr-proxy | TCP JSON-lines ping/render protocol, bounded requests/assets, connection cap, loopback default, client, CLI, end-to-end TCP test and shutdown hook | Authentication, encryption, authorization, lifecycle hardening, protocol conformance suite |
| futr-ffi | C ABI cdylib, schema-1 PNG rendering, optional base64 texture map, thread-local error retrieval, explicit output memory release | Java FFM wrapper, ABI compatibility tests on each OS/architecture |

GitHub Actions tests the Rust workspace and runs Clippy. Tests include IR round-trips, Java wire-format fields, capture limits/translator selection, geometry, pixels, PNG encoding, bounded proxy input, and a TCP client/server render.

## Migration sequence

1. **IR and wire format** — implemented for the documented schema-1 command set; continue adding Java-generated fixtures.
2. **Compatibility and translation** — core contracts ported; dynamic loading and adapter ecosystems remain future work.
3. **Rendering engine** — initial CPU 2D renderer and geometry data ported; establish visual parity against reference images.
4. **Proxy** — Rust server/client and CLI ported; harden the network boundary before remote use.
5. **Native embedding** — C ABI and header implemented; build and test the JVM FFM wrapper and native libraries on supported platforms.
6. **Fabric bridge** — implement the smallest possible JVM entrypoint that loads the native Rust library and forwards capture data. Keep rendering and translation in Rust.
7. **Release and cleanup** — build for supported targets, publish packaged binaries/libraries, maintain license notices, then remove Java engine modules only after parity is verified.

## Important boundaries

- A Rust rewrite does not make arbitrary Java mod bytecode directly executable in Rust.
- Fabric is a JVM mod loader. A Fabric integration needs a JVM-loaded bridge/entrypoint; the goal is to keep that bridge thin and all core rendering/translation logic in Rust.
- The current Rust renderer is CPU-based and not a complete replacement for Java2D or GPU graphics stacks.
- Fontdue rasterizes individual glyphs; advanced shaping and bidirectional text support are not claimed.
- 3D geometry data types do not imply a working 3D renderer.
- The TCP proxy is unauthenticated and unencrypted. Loopback-only is the safe default; remote opt-in is not a security layer.
- The native ABI requires callers to provide valid memory ranges and release allocated buffers with the matching function.
- Untrusted capture payloads are data and are never loaded as code.

## Acceptance criteria before removing Java

- Schema-1 JSON golden fixtures match the documented Java wire format.
- Supported operations render against agreed golden PNG fixtures within defined tolerances.
- All capture metadata, asset bounds, translator selection and diagnostics have compatibility tests.
- Proxy request/response, limits, error handling, and client behavior have integration tests.
- The JVM native bridge is packaged and tested on each declared OS/architecture.
- CI produces reproducible release artifacts for supported targets.
- Licensing and third-party notices have been audited for every distributed binary.
