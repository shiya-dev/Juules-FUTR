# Project structure

The active FUTR implementation is the Rust workspace in rust/. Java modules at the repository root are retained temporarily as a behavioral reference, except for the Fabric module, which is now the thin JVM native bridge.

## Rust workspace

| Path | Purpose |
|---|---|
| rust/crates/futr-ir/ | Versioned scene IR, JSON codec, and input validation |
| rust/crates/futr-compat/ | Capture source metadata, bounded payload/assets, translator API and registry |
| rust/crates/futr-engine/ | 2D CPU renderer, font and texture stores, 3D geometry foundation |
| rust/crates/futr-proxy/ | TCP JSON-lines server/client and command-line server |
| rust/crates/futr-ffi/ | C ABI cdylib, native headers and JVM/native host boundary |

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
           /    \
     futr-proxy  futr-ffi
           |        |
      client app  thin JVM/Fabric bridge

The Fabric bridge is JVM-loaded because Fabric uses Java entrypoints. It sends schema-1 scene JSON and optional assets to the Rust library through the stable FFM API; it does not contain a second renderer or translator.

## Historical reference tree

| Path | Original responsibility |
|---|---|
| futr-ir/ | Java schema model and JSON codec |
| futr-compat/ | Java capture documents and translator SPI |
| futr-engine/ | Java interpreter, Java2D renderer, texture store, geometry |
| futr-proxy/ | Java TCP JSON-lines proxy |
| futr-fabric-capture/ | Now the thin Rust native bridge; not a legacy engine |

Do not add new core features to Java reference modules. New core functionality belongs in the Rust workspace.

## Where to make a change

| Goal | Start here |
|---|---|
| Add a portable rendering operation | rust/crates/futr-ir, then update engine and schema tests |
| Translate a capture format | rust/crates/futr-compat |
| Add a 2D backend feature or texture handling | rust/crates/futr-engine |
| Add a proxy operation or protocol field | rust/crates/futr-proxy |
| Add 3D geometry data | rust/crates/futr-engine/src/geometry.rs |
| Change the native ABI | rust/crates/futr-ffi and rust/crates/futr-ffi/include/futr.h |
| Add a Fabric capture hook | futr-fabric-capture; keep validation/rendering in Rust |

Cargo output is written to rust/target/ and ignored by Git. Do not commit generated build files.
