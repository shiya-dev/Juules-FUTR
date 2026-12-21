# FUTR — Universal Translator & Renderer

**Status: 0.2.0-alpha · platform-neutral IR, translator SPI, Java2D renderer, local proxy, and 3D geometry foundation**

FUTR is an open, platform-neutral rendering translation runtime. It captures rendering intent from one runtime, translates it into a versioned intermediate representation (IR), and reproduces that output through compatible rendering backends. It is not limited to Fern, Minecraft, Fabric, Geyser, or Bedrock.

FUTR is MIT licensed. Integrations are independent modules so contributors can build adapters for different games, loaders, mod APIs, UI systems, custom engines, and render-trace formats.

## Get the complete source

The repository stores the complete 0.2.0-alpha source snapshot in [FUTR-0.2.0-alpha.tar.gz](FUTR-0.2.0-alpha.tar.gz).

After cloning the repository, extract the snapshot into the repository root:

```bash
tar -xzf FUTR-0.2.0-alpha.tar.gz
```

The archive includes the Gradle project, all modules, tests, docs, examples, CI workflow, and the MIT license. SHA-256:

```text
6a714866d78ca0025fadcd5bfe9c8b9e1a7d591c9e12eee1addbd381fa0f0877
```

## Current implementation

- Versioned scene IR: typed 2D drawing operations, transforms, clipping, text, and texture references with strict JSON decoding.
- Translator extension API: deterministic ServiceLoader discovery, source-format descriptors, bounded immutable capture documents, translator priority, and explicit unsupported-operation reporting.
- Built-in translator: decodes FUTR IR JSON documents into validated scenes.
- Interpreter and Java2D backend: renders supported scenes to PNG with command, coordinate, and graphics-state limits.
- Local rendering proxy: TCP JSON-lines client/server, bounded image assets, PNG response, loopback-only default binding, and explicit remote opt-in.
- Fabric capture-agent shell: Java-side capture handoff API for Minecraft 26.3 / Fabric 0.19.5. Automatic interception is not implemented yet.
- 3D geometry foundation: validated vertices, indexed meshes, and immutable 4×4 matrix operations. This is data infrastructure, not a GPU renderer.
- Smoke tests: geometry math, capture immutability, translator selection, scene decoding, local rendering, and proxy networking.

## What is not implemented yet

FUTR does not currently execute arbitrary third-party mod bytecode or reproduce every game renderer. These remain separate engineering projects:

- Automatic capture hooks for each supported game, loader, mod API, and render pipeline.
- Translation adapters for Blaze3D/LWJGL, OpenGL, Vulkan, DirectX, custom shaders, and engine-specific render graphs.
- GPU-backed 3D rendering, materials, lighting, post-processing, particles, skeletal animation, and model formats.
- Game-state replication for interactive widgets that depend on inventories, entities, world state, input, or server authority.
- Secure remote session transport, authentication, streaming, and client integrations.
- Compatibility tests against real mods and real game versions.

A translator can only reproduce data it can observe and understand. Unsupported source operations must be reported; they must not silently replace a complex Java-rendered panel with an unrelated Bedrock-style approximation.

## Platform-neutral architecture

```text
Game / mod / custom engine / renderer trace
                    |
         platform-specific capture adapter
                    |
       bounded CaptureDocument + source ID
                    |
           FUTR translator registry
                    |
          versioned FUTR scene IR
                    |
       interpreter + backend capabilities
             /              \
        Java2D             future GPU backends
             \              /
                render proxy
                    |
        frame stream / client adapter
```

Minecraft is one possible integration, not the product boundary. Future capture modules can target Fabric, Forge, NeoForge, Quilt, standalone Java applications, other game engines, or custom renderers, provided they can expose operations and assets safely. Non-Java source runtimes can submit FUTR documents through a protocol client without loading Java code into the source process.

## Security model

- Capture payloads and attached assets have hard size and count limits and are defensively copied.
- Translators are trusted Java extensions loaded into the process. Do not install translator plugins from untrusted sources.
- The proxy defaults to `127.0.0.1`. Do not expose the current unauthenticated alpha protocol directly to the internet.
- FUTR IR is interpreted as a known command set; it is not Java bytecode and is not a sandbox for arbitrary mods.
- Network authentication, encryption, authorization, and replay protection are required before remote multi-user deployment.

## Requirements

- JDK 25 for the configured Gradle build and optional Minecraft 26.3 Fabric module.
- Included Gradle wrapper bootstraps Gradle 9.6.0.
- Fabric Loader 0.19.5 and Loom 1.17-SNAPSHOT for the optional Fabric capture module.

The IR, compatibility API, engine, and proxy are designed to remain independent of Minecraft libraries.

## Build and run

```bash
./gradlew check smokeTest
./gradlew :futr-proxy:run
```

The proxy listens on `127.0.0.1:18765` by default. It refuses non-loopback binds unless `FUTR_ALLOW_REMOTE=true` is set. That option only changes binding; it does not add authentication or make public exposure safe.

Build the optional Fabric capture shell with JDK 25:

```bash
./gradlew :futr-fabric-capture:build
```

## Test status

The core modules were compiled with `javac --release 21` in the development environment. Geometry, translator registry, and local proxy smoke tests passed. The full Gradle/Fabric build has not yet been verified because Gradle distribution resolution was unavailable in that environment.

## Modules

| Module | Responsibility |
|---|---|
| `futr-ir` | Scene and render-command model, strict JSON codec |
| `futr-compat` | Platform-neutral capture document and translator extension SPI |
| `futr-engine` | Interpreter, backend contract, Java2D renderer, texture store, geometry data |
| `futr-proxy` | Local render service and Java protocol client |
| `futr-fabric-capture` | Optional Fabric capture shell and Java-side adapter handoff |

## Direction

1. Define backend capability negotiation and expand the IR to render passes, 3D geometry, materials, shader parameters, and animation tracks.
2. Add real capture adapters for Java UI and graphics APIs, with compatibility matrices per game/loader/version.
3. Implement a GPU renderer and resource pipeline behind the same backend interface.
4. Add a versioned, authenticated transport suitable for remote clients and non-Java runtimes.
5. Build optional adapters for game clients, server platforms, UI frameworks, and Geyser-like protocol bridges.

After extracting the source bundle, see [architecture notes](docs/architecture.md), [the IR specification](docs/ir-spec.md), and the [translator adapter guide](docs/adapter-development.md).
