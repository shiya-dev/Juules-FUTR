# FUTR code reference

This is a map of the current alpha source. It describes what the checked-in code does today, not future goals.

## The rendering flow

A normal FUTR rendering request follows this path:

1. A capture adapter describes its source using `CaptureSource` and packages bytes/assets into a `CaptureDocument`.
2. `FutrTranslatorRegistry` selects a compatible `FutrTranslator`.
3. The translator returns a `TranslationResult` containing a `FutrScene` and any unsupported operations or diagnostics.
4. `FutrInterpreter` checks and executes the scene commands against a `RenderBackend`.
5. `AwtRenderBackend` currently draws supported 2D operations.
6. `FutrFrameRenderer` returns a Java image or PNG bytes.
7. The optional local proxy allows another process to send a scene and receive a PNG.

The Fabric API shell exposes a handoff point, but the current alpha does not automatically intercept every Minecraft rendering call.

## 1. Common scene format — `futr-ir/`

Package: `dev.fern.futr.ir`

| File | Responsibility |
|---|---|
| `FutrScene.java` | Top-level immutable scene: schema version, output width/height, ordered command list, and scene limits. |
| `RenderCommand.java` | The supported 2D command vocabulary: state push/pop, translation, scale, rotation, clipping, rectangles, rounded rectangles, text, and textures. |
| `SceneJsonCodec.java` | Converts scenes to and from the versioned JSON representation. Unknown operation names are rejected. |
| `Json.java` | Small dependency-free JSON parser/serializer used by the wire format. It rejects malformed syntax and duplicate object keys. |

**Where to work:** add a new portable operation to `RenderCommand`, then update `SceneJsonCodec`, the interpreter, each relevant backend, and the IR specification. An operation is not implemented merely because it appears in the schema.

## 2. Source compatibility and translation — `futr-compat/`

Package: `dev.fern.futr.compat`

| File | Responsibility |
|---|---|
| `CaptureSource.java` | Identifies the capture format, its version, the source platform, optional loader, and optional mod. |
| `CaptureDocument.java` | Holds the source payload plus binary assets. It makes defensive copies and enforces payload, asset-count, per-asset, and total-asset limits. |
| `FutrTranslator.java` | Service-provider interface implemented by source-specific translators. |
| `FutrTranslatorRegistry.java` | Registers translators, discovers Java service providers, ranks matching translators deterministically, and invokes the selected translator. |
| `FutrIrJsonTranslator.java` | Built-in translator for captures already encoded as FUTR IR JSON schema version 1. |
| `TranslationResult.java` | Returns the translated scene with unsupported-operation and diagnostic messages. |
| `FutrTranslationException.java` | Exception used when no translator matches or the selected translator fails. |

**Where to work:** add an adapter here when converting a source application's capture format into FUTR IR. A translator should report unsupported features instead of silently pretending they were reproduced.

## 3. Rendering engine — `futr-engine/`

Package: `dev.fern.futr.engine`

| File | Responsibility |
|---|---|
| `FutrInterpreter.java` | Validates and executes commands in order. Enforces coordinate, text, texture-ID, and render-state stack limits. |
| `RenderBackend.java` | Backend interface for the rendering operations currently represented by the 2D IR. |
| `AwtRenderBackend.java` | Java2D implementation. Draws to an in-memory ARGB image and supports the current 2D commands. |
| `FutrFrameRenderer.java` | Convenience API for rendering a scene to a `BufferedImage` or PNG bytes. |
| `TextureStore.java` | Per-render texture lookup table with basic image dimension checks. |

### 3D geometry foundation

Package: `dev.fern.futr.engine.geometry`

| File | Responsibility |
|---|---|
| `FutrMatrix4.java` | Immutable 4×4 column-major matrix using column vectors and OpenGL-style transform conventions. Includes identity, translation, scale, perspective, multiplication, and vector transformation. |
| `FutrVertex.java` | Validated vertex payload with position, UV, linear RGBA color, and normal components. |
| `FutrMesh.java` | Immutable indexed mesh with triangle, line, or point topology and index validation. |

**Important:** these geometry classes are data foundations. They are not a completed 3D renderer, GPU backend, model loader, shader translator, or animation system.

## 4. Process proxy — `futr-proxy/`

Package: `dev.fern.futr.proxy`

| File | Responsibility |
|---|---|
| `FutrProxyServer.java` | Accepts bounded JSON-lines requests, handles ping/render operations, validates and decodes texture assets, invokes the renderer, and returns PNG data as Base64. |
| `FutrProxyClient.java` | Sends ping/render requests and decodes the PNG response. |
| `FutrProxyMain.java` | Command-line entry point for selecting bind host and port. Remote binding requires the explicit `FUTR_ALLOW_REMOTE=true` environment setting. |

The alpha proxy has no authentication or encryption. It defaults to loopback and should not be exposed directly to the public internet.

## 5. Fabric capture integration — `futr-fabric-capture/`

Package: `dev.fern.futr.fabric`

| File | Responsibility |
|---|---|
| `FutrCommonEntrypoint.java` | Fabric common entry point; logs that the FUTR common runtime loaded. |
| `FutrClientEntrypoint.java` | Fabric client entry point; announces that the capture API is initialized. |
| `FutrCaptureApi.java` | Public Java handoff API. Allows adapters to register source-object-to-scene adapters, configure the local proxy client, capture a registered source object, and request PNG rendering. |
| `fabric.mod.json` | Fabric metadata, entrypoint names, and supported dependency declarations. |

This module is optional. The entrypoints do not themselves hook every GUI, HUD, model, shader, or mod rendering method.

## 6. Tests

| File | What it checks |
|---|---|
| `futr-engine/src/test/.../GeometrySmokeTest.java` | Matrix transforms, perspective values, mesh validation, and invalid vertex rejection. |
| `futr-compat/src/test/.../FutrTranslatorRegistrySmokeTest.java` | Translator registration, selection, and translation behavior. |
| `futr-proxy/src/test/.../FutrLocalSmokeTest.java` | Local scene/proxy request-response and PNG rendering path. |

These are smoke tests: they establish basic contracts, not exhaustive correctness or broad game/mod compatibility.

## 7. Build and project configuration

| File/folder | Responsibility |
|---|---|
| `settings.gradle.kts` | Declares the Gradle project name and module list. |
| Root `build.gradle.kts` | Shared group/version, Java toolchain settings, repositories, and aggregate smoke-test task. |
| `gradle.properties` | Shared Gradle runtime and Minecraft/Fabric version values. |
| `gradle/wrapper/gradle-wrapper.properties` | Pins Gradle distribution URL and checksum. |
| `gradlew` | Bash entry point that delegates to the pinned Gradle bootstrap script. |
| `scripts/bootstrap-gradle.sh` | Downloads Gradle 9.6.0 if needed, checks its SHA-256, caches it, and runs Gradle. |
| `futr-*/build.gradle.kts` | Per-module dependencies, tasks, and (for the Fabric module) Loom configuration. |
| `.github/workflows/ci.yml` | GitHub Actions build and smoke-test workflow. |
| `.gitignore` | Excludes generated Gradle/build files. |

The repository currently includes `gradlew` but not `gradlew.bat`. On Windows, use WSL/Git Bash or install the pinned Gradle version and run it directly.

## 8. Examples and documentation

- `examples/panel-scene.json`: sample versioned scene document.
- `docs/START_HERE.md`: beginner explanation of FUTR and the pipeline.
- `docs/BUILD_AND_RUN.md`: local requirements and commands.
- `docs/PROJECT_STRUCTURE.md`: folder map and where changes belong.
- `docs/architecture.md`: design boundaries and data flow.
- `docs/ir-spec.md`: portable scene schema and supported operations.
- `docs/adapter-development.md`: how to add translators.
- `docs/LICENSING.md`: plain-language guide to the current project license.
- `THIRD_PARTY_NOTICES.md`: boundaries between FUTR's code and third-party licenses.

## How to add a translator

1. Implement `FutrTranslator`.
2. Give it a stable lowercase ID.
3. Implement `supports(CaptureSource)` so it only claims formats and versions it understands.
4. Convert the payload to a `FutrScene`.
5. Put unsupported source operations in `TranslationResult.unsupportedOperations()` and useful information in diagnostics.
6. Register it with the registry or expose it as a Java service provider.
7. Add fixtures and tests for supported, malformed, and unsupported inputs.

Do not execute arbitrary class files from captured data. Capture payloads are data to validate and translate, not code to load.
