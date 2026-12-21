# Historical Java alpha code reference

> **This document describes the original Java 0.2.0-alpha implementation only.** It is kept as a migration reference and is not the active Rust architecture. The current Rust workspace and build instructions are in [rust/README.md](../rust/README.md) and [docs/RUST_MIGRATION.md](RUST_MIGRATION.md).

## Original Java pipeline

The earlier implementation used the following flow:

1. A Java capture adapter created a `CaptureDocument`.
2. `FutrTranslatorRegistry` selected a Java `FutrTranslator`.
3. The translator returned a `FutrScene`.
4. `FutrInterpreter` validated and executed commands.
5. `AwtRenderBackend` drew supported 2D operations.
6. `FutrFrameRenderer` returned a Java image or PNG.
7. The Java proxy accepted requests over TCP JSON-lines.

The current Rust equivalents are in the crates documented in [rust/README.md](../rust/README.md).

## Historical module map

| Java module | Previous responsibility | Rust replacement |
|---|---|---|
| `futr-ir/` | Scene model, command types, JSON codec | `rust/crates/futr-ir/` |
| `futr-compat/` | Capture envelope and translator SPI | `rust/crates/futr-compat/` |
| `futr-engine/` | Interpreter, Java2D backend, textures, geometry | `rust/crates/futr-engine/` |
| `futr-proxy/` | TCP JSON-lines proxy server/client | `rust/crates/futr-proxy/` |
| `futr-fabric-capture/` | Fabric entrypoints and capture handoff | Thin JVM/native adapter using `rust/crates/futr-ffi/` |

The Java source tree is retained temporarily for comparison. Do not add new renderer or translator functionality to the Java reference modules.
