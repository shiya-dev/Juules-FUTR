# FUTR Rust migration

FUTR is being rewritten in Rust. The migration is incremental: the existing Java alpha remains available as a behavioral reference until each Rust subsystem reaches verified parity.

## Migration order

1. **IR and wire format** — portable scene types, strict JSON codec, schema validation.
2. **Compatibility and translation** — capture descriptors, translator contract, registry, diagnostics, and asset limits.
3. **Rendering engine** — interpreter, backend contract, 2D renderer, texture store, then geometry utilities.
4. **Proxy** — bounded JSON-lines protocol, PNG response path, local-first networking, and explicit remote-security controls.
5. **Capture adapters** — source-specific adapters kept outside the platform-neutral core.
6. **Release and cleanup** — cross-platform builds, documentation, compatibility fixtures, and removal of the Java implementation only after parity checks.

## Current Rust status

The first Rust workspace lives in `rust/`. Its initial crate, `futr-ir`, implements schema 1 scene data and operations, JSON round-tripping, strict unknown-field/operation rejection, and validation for schema version, dimensions, command count, finite numeric values, and non-empty texture asset IDs.

## Compatibility guarantees

- Schema 1 field names and operation names remain stable.
- Unknown schema versions and operations are errors.
- JSON is data; captured payloads are never executed as code.
- Unsupported source features must be reported by translators.
- The Rust rewrite does not imply automatic compatibility with every game, mod, graphics API, or renderer.

## License

The Rust implementation is part of this repository and follows the repository's current PolyForm Noncommercial 1.0.0 license. Third-party dependencies and assets retain their own license terms.
