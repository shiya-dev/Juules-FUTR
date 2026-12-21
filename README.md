# FUTR — Universal Translator & Renderer

**A rendering-compatibility platform designed for many source runtimes and clients, not just Fern or Minecraft.**

FUTR aims to capture rendering operations from a source application, translate them into a stable intermediate representation (IR), and reproduce the result through compatible rendering backends.

The project is an early alpha. It currently includes a limited 2D rendering path, a local proxy, a translator extension API, and foundational 3D geometry data types. It does **not** yet capture every mod or reproduce every graphics API.

> **License:** The current repository declares the **PolyForm Noncommercial License 1.0.0** (SPDX: `PolyForm-Noncommercial-1.0.0`). This is a source-available, noncommercial license, not an OSI-approved open-source license. It permits modifications and distribution of copies, including modified versions, for permitted noncommercial purposes. Commercial purposes are not permitted under this license. Read [LICENSE](LICENSE) and [the plain-language guide](docs/LICENSING.md). Third-party components retain their own licenses.

## Start here

New to FUTR? Follow these guides in order:

1. [Start here: what FUTR does](docs/START_HERE.md)
2. [Build and run](docs/BUILD_AND_RUN.md)
3. [Project structure](docs/PROJECT_STRUCTURE.md)
4. [Architecture](docs/architecture.md)
5. [Adapter development](docs/adapter-development.md)
6. [Intermediate representation specification](docs/ir-spec.md)
7. [Licensing guide](docs/LICENSING.md)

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

## Rust implementation (migration in progress)

FUTR is being migrated to a **Rust-only implementation**. The existing Java
modules are legacy code during this transition; they have not all been ported
or removed yet. Rust is the target implementation for the core, IR, capture and
translation APIs, renderer, assets, proxy, and portable integrations.

Current Rust workspace crates:

- `futr-core`: versioned scene data, JSON codec, and boundary validation.
- `futr-render`: deterministic CPU RGBA renderer for currently supported
  primitives.
- `futr-capture`: bounded source capture documents and translator registry.
- `futr-bridge`: versioned, bounded, transport-neutral interoperability
  protocol.
- `futr-host`: embeddable per-connection bridge endpoint.
- `futr-pipeline`: composes capture, translation, and rendering.
- `futr-ir`: legacy-compatible rendering scene schema and command validation.
- `futr-geometry`: validated vertices, indexed meshes, and column-major 4×4 transforms.
- `futr-assets`: bounded, thread-safe RGBA texture storage.

The Rust implementation does not yet have parity with all legacy Java features.
In particular, the full command set, text shaping, integration of texture assets into render commands, complete
transform/clip renderer, and Rust proxy are still migration
work. See [the Rust-only migration plan](docs/RUST_MIGRATION.md) for the source
mapping and completion criteria.

## FUTR and FUTRRust are different

- **FUTR** is a universal rendering and translation framework. It is designed
  for multiple source runtimes and clients; it is not a Minecraft server.
- **FUTRRust** is a separate Rust-native Minecraft server platform intended to
  play a role comparable to Fabric, including server runtime and mod/plugin
  support.

FUTR will expose stable Rust APIs and a versioned bridge so FUTRRust and other
hosts can integrate without FUTR depending on server internals. Fabric itself
uses JVM APIs, so a Rust-only FUTR cannot be loaded directly as an ordinary
Fabric mod; Fabric capture requires an external bridge or a separately
maintained JVM-side adapter. That adapter is not part of the Rust-only FUTR
core.

Run Rust checks with:

```bash
cargo fmt --all -- --check
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
```

## Project layout

The Gradle project is now unpacked into normal source folders:

| Folder | Purpose |
|---|---|
| `futr-ir/` | Rendering scene model, commands, and JSON codec |
| `futr-compat/` | Capture documents and translator extension API |
| `futr-engine/` | Interpreter, rendering backends, textures, and geometry |
| `futr-proxy/` | Local rendering proxy and client |
| `futr-fabric-capture/` | Optional Fabric capture integration |
| `docs/` | User guides, architecture, format, and adapter documentation |
| `examples/` | Example FUTR scene documents |
| `scripts/` | Helper scripts, including the Gradle bootstrapper |

## Requirements

- JDK 25 is configured for the full Gradle build and optional Fabric module.
- The included `gradlew` script bootstraps Gradle 9.7.1 and verifies the downloaded distribution against its pinned SHA-256 checksum.
- The optional Fabric module targets Minecraft 26.3 and Fabric Loader 0.19.5.

The platform-neutral modules are designed to avoid depending on Minecraft classes.

## Build and run

From a Bash-compatible shell at the project root:

```bash
./gradlew check smokeTest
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

The bootstrap script requires Bash, `curl`, `unzip`, and `sha256sum`. On Windows, use WSL/Git Bash or install Gradle 9.6.0 and invoke `gradle` directly; this repository does not currently include `gradlew.bat`.

## Compatibility approach

FUTR is designed to remain independent of Fern, one Minecraft server, Bedrock, Geyser, or one game. Future adapters may target Fabric, Forge, NeoForge, Quilt, standalone Java applications, other engines, graphics APIs, and external render traces.

The core rule is: **capture what the source actually does, translate what FUTR understands, and report what it cannot reproduce.** Unsupported rendering must not be silently replaced with an unrelated approximation.

## Licensing and contributions

The current repository declares PolyForm Noncommercial 1.0.0 for FUTR-owned project code. The license allows modifications and redistribution for permitted noncommercial purposes; it does not grant commercial-use rights. Review [docs/LICENSING.md](docs/LICENSING.md), especially the notes about prior releases and third-party materials.

The original bundled archive has been removed after extracting its source files into normal folders. The source tree is now browsable. Any new release archive must be generated from this arranged tree and checked for consistent license notices before publication.

A change to the current repository's license does not retroactively revoke rights already granted under an earlier MIT distribution. Third-party libraries, game APIs, plugins, assets, fonts, shaders, and other bundled materials are not automatically relicensed by FUTR's project license. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
