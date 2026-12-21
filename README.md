# FUTR — Universal Translator & Renderer

**A rendering compatibility project for many runtimes — not just Minecraft.**

FUTR is intended to capture rendering operations from a source runtime, translate them into a stable intermediate representation (IR), and reproduce them through compatible rendering backends.

It is currently an early alpha. The project has a working 2D rendering path, a local proxy, a translator extension API, and the beginning of a 3D data model. It does **not** yet capture every Java mod or render every graphics API.

> **License notice:** FUTR is source-available under the custom FUTR Source-Available License 1.0. It is not an OSI-approved open-source project. You may read, clone, and build it for non-commercial purposes, but this license does not permit distributing modified versions or selling/commercially exploiting the software. See [LICENSE](LICENSE). Third-party components retain their own licenses.

## Start here

If this is your first time seeing FUTR, read these in order:

1. [What FUTR is and how it works](docs/START_HERE.md)
2. [Build and run guide](docs/BUILD_AND_RUN.md)
3. [Project map](docs/PROJECT_STRUCTURE.md)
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

- Run arbitrary third-party Minecraft mods or arbitrary Java bytecode in a standalone proxy.
- Automatically capture every Java GUI, HUD, model, shader, or rendering operation.
- Reproduce all OpenGL, Vulkan, DirectX, LWJGL, or custom engine behavior.
- Provide a completed GPU-backed 3D renderer.
- Guarantee that every source mod can be translated without an adapter.
- Provide secure public remote streaming. The alpha proxy is local-first and unauthenticated.

These are planned engineering areas, not completed features.

## Project layout

| Folder | What it contains |
|---|---|
| `futr-ir/` | Rendering scene model, commands, and JSON codec |
| `futr-compat/` | Capture documents and translator extension API |
| `futr-engine/` | Interpreter, renderer backend, textures, and geometry |
| `futr-proxy/` | Local rendering proxy and client |
| `futr-fabric-capture/` | Optional Fabric capture integration shell |
| `docs/` | Beginner guides, architecture, format and adapter documentation |
| `examples/` | Example FUTR scene documents |
| `scripts/` | Helper scripts |

## Requirements

- JDK 25 is the configured toolchain for the full Gradle build and optional Fabric module.
- Gradle 9.6.0 is configured through the included wrapper.
- The optional Fabric module targets Minecraft 26.3 and Fabric Loader 0.19.5.

The platform-neutral modules are designed to avoid depending on Minecraft classes.

## Build

From the repository root:

```bash
./gradlew check
```

Run the proxy:

```bash
./gradlew :futr-proxy:run
```

The proxy listens on `127.0.0.1:18765` by default. Do not expose it to the public internet: the alpha protocol has no authentication or encryption.

Build the optional Fabric capture shell:

```bash
./gradlew :futr-fabric-capture:build
```

On Windows, use `gradlew.bat` if supplied by your checkout; otherwise run the Gradle wrapper from a compatible environment.

## Example

See [examples/panel-scene.json](examples/panel-scene.json) for a small scene document.

## Compatibility approach

FUTR is not tied to Fern, a particular Minecraft server, Bedrock, Geyser, or one game. Future adapters may target Fabric, Forge, NeoForge, Quilt, standalone Java programs, other engines, graphics APIs, and external render traces.

The core rule is: **capture what the source actually does, translate what FUTR understands, and report what it cannot reproduce.** Do not silently replace complex source rendering with an unrelated approximation.

## Contributing and permissions

The source is visible so people can inspect the design, report bugs, and discuss compatibility. Contributions or redistributed forks must follow the license. The license currently does not grant permission to distribute modified versions. Ask the copyright holder for additional permission before publishing a fork, port, or commercial integration.

