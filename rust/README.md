# FUTR Rust rewrite

This directory is the Rust implementation of FUTR. The existing Java alpha remains at the repository root during the migration so that its behavior and wire format can be used as a reference until Rust parity is verified.

## Workspace

- `crates/futr-ir`: portable schema-1 scene types, strict JSON decoding, validation, and encoding.

## Build

Install a current stable Rust toolchain, then run:

```sh
cd rust
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Migration rule

The Rust implementation must preserve documented behavior where practical, reject unsupported operations rather than silently inventing output, and keep capture adapters, render backends, and transport separate from the portable IR.

The Java source is not removed until equivalent Rust behavior is implemented and checked. This is an incremental rewrite, not a claim that the whole platform has already been ported.
