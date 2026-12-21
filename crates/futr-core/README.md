# futr-core

The first Rust crate in FUTR. It defines a renderer-independent, versioned scene
model and a validated JSON codec.

## Scope

- Stable scene format versioning.
- Rectangle and text draw commands.
- Explicit RGBA colors.
- Validation of dimensions, command counts, finite coordinates, positive extents,
  font sizes, and text size.
- JSON encode/decode with validation on both boundaries.

This crate does not perform text shaping, rasterization, GPU work, source capture,
or Java/Bedrock protocol translation. Those belong in separate crates/adapters.
Keeping this crate platform-neutral lets every adapter and backend share the same
contract.

## Use

```toml
[dependencies]
futr-core = { path = "../futr-core" }
```

Run tests from the repository root with `cargo test --workspace`.
