# Project structure

The active FUTR implementation is the Rust workspace in rust/. Java modules at the repository root are retained temporarily as a reference for porting and compatibility tests.

## Rust workspace

| Path | Purpose |
|---|---|
| rust/crates/futr-ir/ | Versioned scene IR, JSON codec, and input validation |
| rust/crates/futr-compat/ | Capture source metadata, bounded payload/assets, translator API and registry |
| rust/crates/futr-engine/ | 2D CPU renderer, font and texture stores, 3D geometry foundation |
| rust/crates/futr-proxy/ | TCP JSON-lines server/client and command-line server |

## How the crates fit together

    Source runtime / application
              |
       capture adapter
              |
      futr-compat (Rust)
              |
          futr-ir
              |
        futr-engine
              |
        futr-proxy
              |
         client process

A future Fabric integration will remain a small JVM-side entrypoint because Fabric loads JVM mods. That bridge will call the Rust runtime through a native interface; it will not contain a second rendering or translation engine.

## Historical reference tree

| Path | Original responsibility |
|---|---|
| futr-ir/ | Java schema model and JSON codec |
| futr-compat/ | Java capture documents and translator SPI |
| futr-engine/ | Java interpreter, Java2D renderer, texture store, geometry |
| futr-proxy/ | Java TCP JSON-lines proxy |
| futr-fabric-capture/ | Original Fabric entrypoints and capture API |

Do not add new core features to the Java reference modules unless the task explicitly concerns the legacy comparison path. New core functionality belongs in the Rust workspace.

## Where to make a change

| Goal | Start here |
|---|---|
| Add a portable rendering operation | rust/crates/futr-ir, then update engine and schema tests |
| Translate a capture format | rust/crates/futr-compat |
| Add a 2D backend feature or texture handling | rust/crates/futr-engine |
| Add a proxy operation or protocol field | rust/crates/futr-proxy |
| Add 3D geometry data | rust/crates/futr-engine/src/geometry.rs |
| Add a Fabric capture hook | Future JVM bridge; keep rendering/translation in Rust |

Cargo output is written to rust/target/ and ignored by Git. Do not commit generated build files.
