# Project structure

FUTR is a Gradle multi-module Java project. Each module has a narrow responsibility so the common scene format can remain independent of any one game or graphics engine.

For descriptions of the individual Java files and what each class currently does, read the [file-by-file code reference](CODE_REFERENCE.md).

## Main modules

| Folder | Purpose | Typical changes |
|---|---|---|
| `futr-ir/` | The portable rendering scene model, command types, and JSON codec. | Add a versioned command or schema feature. |
| `futr-compat/` | Source capture descriptors, bounded payloads, translator interfaces, and translator discovery. | Add an adapter for a source format/runtime. |
| `futr-engine/` | IR interpreter, rendering backend contract, Java2D renderer, texture registry, and geometry foundation. | Add interpreter support or another backend. |
| `futr-proxy/` | Local JSON-lines process boundary and render request/response protocol. | Add or revise proxy protocol operations. |
| `futr-fabric-capture/` | Optional Fabric entrypoints and Java-side capture handoff API. | Add Fabric-specific capture integrations. |

## Supporting folders and files

- `docs/`: beginner guides, architecture notes, schema specification, adapter guide, license guide, and code reference.
- `examples/`: sample FUTR scene documents.
- `scripts/`: Gradle bootstrap helper.
- `.github/workflows/`: automated build and smoke-test workflow.
- Root `build.gradle.kts`, `settings.gradle.kts`, and `gradle.properties`: shared Gradle configuration.
- `gradlew`: Bash launcher for the pinned Gradle bootstrap script.

## Where should I add something?

| Goal | Start here |
|---|---|
| Add a new portable rendering operation | `futr-ir`, then engine/backend and codec support |
| Translate another source format | `futr-compat` |
| Add or change a rendering backend | `futr-engine` |
| Add process communication or response fields | `futr-proxy` |
| Capture Minecraft/Fabric-side data | `futr-fabric-capture` |
| Add or update a test | Matching module's `src/test/` folder |
| Explain design decisions or usage | `docs/` |

## Design boundaries

Keep `futr-ir` platform-neutral: do not add Minecraft, Fabric, LWJGL, or graphics-driver classes to the common scene model.

Keep source-specific behavior in translators or capture adapters. Keep backend-specific drawing code behind `RenderBackend`. The current Java2D backend supports the limited 2D command set; the geometry types are only the data foundation for a future 3D renderer.

The Fabric module is optional. FUTR's common scene and renderer modules should remain usable without a Minecraft installation.
