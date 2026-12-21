# Project structure

This page explains the main folders and where new work belongs.

## Modules

### `futr-ir/` — the common rendering language

Contains the scene data model, supported render commands, JSON parser, and scene codec. Keep this module platform-neutral. Avoid adding Minecraft or graphics-driver dependencies here.

### `futr-compat/` — capture and translation API

Contains capture documents, source descriptors, translator interfaces, and translator discovery. New source formats should generally integrate through this module.

### `futr-engine/` — interpretation and drawing

Contains the interpreter, rendering backend contract, Java2D backend, texture store, and 3D geometry primitives. Future GPU backends should implement the backend contract rather than bypassing the IR.

### `futr-proxy/` — process boundary

Contains the local proxy server and client. Keep protocol validation, size limits, and safe defaults here.

### `futr-fabric-capture/` — optional Minecraft adapter

Contains Fabric entrypoints and a capture handoff API. This is not the core of FUTR and should remain optional.

## Other folders

- `docs/`: user and developer documentation.
- `examples/`: small scene documents for experiments and tests.
- `scripts/`: helper scripts.
- `.github/workflows/`: automated checks.

## Where should I add something?

| Goal | Start here |
|---|---|
| Add a new render command | `futr-ir` |
| Decode a new source format | `futr-compat` |
| Add a rendering backend | `futr-engine` |
| Add remote process communication | `futr-proxy` |
| Capture Minecraft/Fabric operations | `futr-fabric-capture` |
| Explain design decisions | `docs/` |
