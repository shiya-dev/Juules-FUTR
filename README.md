# FUTR — Universal Translator & Renderer

**A rendering-compatibility platform designed for many source runtimes and clients, not just Fern or Minecraft.**

FUTR aims to capture rendering operations from a source application, translate them into a stable intermediate representation (IR), and reproduce the result through compatible rendering backends.

The project is an early alpha. It currently includes a limited 2D rendering path, a local proxy, a translator extension API, and foundational 3D geometry data types. It does **not** yet capture every mod or reproduce every graphics API.

> **License:** FUTR is licensed under the **PolyForm Noncommercial License 1.0.0** (SPDX: `PolyForm-Noncommercial-1.0.0`). This is a source-available, noncommercial license, not an OSI-approved open-source license. It permits changes and distribution of copies, including modified versions, for permitted noncommercial purposes. Commercial purposes are not permitted under this license. Read [LICENSE](LICENSE) for the complete terms. Third-party components retain their own licenses.

## Start here

New to FUTR? Follow these guides in order:

1. [Start here: what FUTR does](docs/START_HERE.md)
2. [Build and run](docs/BUILD_AND_RUN.md)
3. [Project structure](docs/PROJECT_STRUCTURE.md)
4. [Architecture](docs/architecture.md)
5. [Adapter development](docs/adapter-development.md)
6. [Intermediate representation specification](docs/ir-spec.md)

## What FUTR can do today

- Represent supported 2D rendering commands in a versioned scene format.
- Decode and validate scene JSON.
- Translate capture documents through a translator registry.
- Render supported scenes to PNG using a Java2D backend.
- Send render requests to a local TCP JSON-lines proxy.
- Store validated texture assets with size limits.
- Represent 3D vertices, indexed meshes, and 4×4 transforms as foundational data types.
- Provide a Fabric capture handoff API shell.

## What FUTR cannot do yet

- Run arbitrary third-party mods or arbitrary Java bytecode inside a standalone proxy.
- Automatically capture every GUI, HUD, model, shader, or rendering operation.
- Reproduce all OpenGL, Vulkan, DirectX, LWJGL, or custom-engine behavior.
- Provide a completed GPU-backed 3D renderer.
- Guarantee that every source application can be translated without an adapter.
- Provide secure public remote streaming. The alpha proxy is local-first and unauthenticated.

These are future engineering goals, not completed features.

## Project layout

The extracted Gradle project is divided into these modules:

| Folder | Purpose |
|---|---|
| `futr-ir/` | Rendering scene model, commands, and JSON codec |
| `futr-compat/` | Capture documents and translator extension API |
| `futr-engine/` | Interpreter, rendering backends, textures, and geometry |
| `futr-proxy/` | Local rendering proxy and client |
| `futr-fabric-capture/` | Optional Fabric capture integration |
| `docs/` | User guides, architecture, format, and adapter documentation |
| `examples/` | Example FUTR scene documents |
| `scripts/` | Helper scripts |

## Requirements

- JDK 25 is configured for the full Gradle build and optional Fabric module.
- Gradle 9.6.0 is configured through the wrapper.
- The optional Fabric module targets Minecraft 26.3 and Fabric Loader 0.19.5.

The platform-neutral modules are designed to avoid depending on Minecraft classes.

## Build and run

Run checks from the project root:

```bash
./gradlew check
```

Run the local proxy:

```bash
./gradlew :futr-proxy:run
```

The proxy listens on `127.0.0.1:18765` by default. Do not expose it directly to the public internet: the alpha protocol has no authentication or encryption.

Build the optional Fabric capture shell:

```bash
./gradlew :futr-fabric-capture:build
```

On Windows, use `gradlew.bat` if it is included in the checkout.

## Compatibility approach

FUTR is designed to remain independent of Fern, one Minecraft server, Bedrock, Geyser, or one game. Future adapters may target Fabric, Forge, NeoForge, Quilt, standalone Java applications, other engines, graphics APIs, and external render traces.

The core rule is: **capture what the source actually does, translate what FUTR understands, and report what it cannot reproduce.** Unsupported rendering must not be silently replaced with an unrelated approximation.

## Licensing and contributions

The repository's current project license is PolyForm Noncommercial 1.0.0. Contributors and users must read the complete terms in [LICENSE](LICENSE). The license allows modifications and redistribution for permitted noncommercial purposes; it does not grant commercial-use rights.

The archive currently stored in the repository is a legacy package and must be rebuilt from the arranged source tree before it is treated as a current release artifact. Do not assume a license-file change rewrites files inside an already-created archive or changes rights previously granted under an earlier distribution.

Third-party libraries, game APIs, plugins, assets, and other bundled materials are not automatically relicensed by FUTR's project license. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
