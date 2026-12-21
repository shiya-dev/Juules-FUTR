# FUTR Rust workspace

This workspace contains the active FUTR implementation. The original Java alpha remains outside this directory only as a temporary behavioral reference.

## Crates

- **futr-ir** — schema-1 scene types, strict JSON decoding/encoding, dimension and command validation.
- **futr-compat** — capture source metadata, bounded capture payloads/assets, translator SPI/registry, built-in IR JSON translator, unsupported-operation and diagnostic reporting.
- **futr-engine** — CPU raster backend for 2D operations, PNG output, texture decoding and limits, font rasterization through fontdue, and 3D matrix/vertex/mesh data types.
- **futr-proxy** — bounded TCP JSON-lines server/client and futr-proxy executable.

## Build, test and lint

Requires Rust 1.88 or newer:

    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --all -- --check

## Run the proxy

    cargo run -p futr-proxy -- --help
    cargo run -p futr-proxy -- --host 127.0.0.1 --port 18765

Protocol version 1 supports:
- ping: reports proxy availability and protocol version.
- render: accepts a schema-1 scene with optional base64 image assets and returns PNG image bytes as base64.

The default bind address is loopback. Remote binding requires FUTR_ALLOW_REMOTE=true, but the protocol still has no authentication or encryption. Never expose this alpha proxy directly to the public internet.

Set FUTR_FONT_PATH to a valid TTF/OTF file for the proxy's default SansSerif family. Library users can call FontStore::insert to register their own font bytes.

## Known limitations

- The renderer is CPU-based and supports only the schema-1 2D drawing vocabulary.
- Text drawing uses individual glyph rasterization; advanced shaping, bidirectional layout, and full typographic fallback are not implemented.
- Clip regions are currently bounded to transformed rectangles; exact GPU/stencil clipping is not provided.
- Geometry types are data structures, not a 3D rendering pipeline.
- No shader translation, game-state synchronization, automatic capture hooks for all mods, or secure remote streaming.
- Rust translator registration is in-process native Rust API registration. Dynamic plugin loading and sandboxing are not implemented.

## Migration rule

Preserve documented scene field names and operation names. Add versioned schema changes rather than silently changing existing data. Captured payloads remain data and must never be executed as code. Do not remove the Java reference implementation until each required Rust subsystem has tests and documented parity.
