# FUTR Rust-Only Migration

## Product boundary

FUTR and FUTRRust are separate projects with different responsibilities.

- **FUTR** is a universal rendering and translation framework. It captures or
  receives rendering descriptions, translates them into a stable intermediate
  representation, and renders through interchangeable backends. It is not a
  Minecraft server platform.
- **FUTRRust** is the separate Rust-native Minecraft server platform. Its role
  is comparable to Fabric: it owns server runtime behavior, game lifecycle,
  networking, worlds, and a Rust mod/plugin environment.

FUTR must remain usable by FUTRRust, desktop applications, tools, other game
runtimes, and remote clients without depending on FUTRRust internals. FUTRRust
may consume FUTR through a versioned API or bridge.

## Target architecture

The final FUTR repository is Rust-only:

```text
Source runtimes / capture adapters
              |
              v
       futr-capture
              |
              v
        futr-compat
              |
              v
           futr-ir
              |
              v
      futr-pipeline
         /       \
        v         v
  futr-render  futr-assets
        |
        v
  render backends
 (CPU / GPU / headless)

Optional:
  futr-bridge <-> FUTRRust / external hosts
  futr-proxy  (Rust process and transport wrapper)
```

The stable scene format and bridge protocol are the public interoperability
boundaries. Core crates must not depend on Minecraft, Fabric, a particular
windowing system, or a specific server implementation.

## Migration rules

1. Port behavior before deleting the Java implementation.
2. Preserve existing JSON formats or provide explicit versioned migrations.
   Do not silently change field names, enum values, coordinate conventions, or
   color semantics.
3. Add parity fixtures and tests for every migrated subsystem.
4. Keep platform-specific capture outside the portable core.
5. Do not claim a Fabric in-process plugin is Rust: Fabric's loader and APIs are
   JVM-based. A Rust-only FUTR can support Fabric through an external capture
   bridge or a separately maintained JVM adapter, but the FUTR core, renderer,
   proxy, and public APIs remain Rust. FUTRRust can integrate natively.
6. Remove Gradle, Java source, and Java CI only after all required behavior has
   a tested Rust replacement and the user-facing migration path is documented.

## Source-to-Rust migration map

| Existing Java area | Rust destination | Required parity |
|---|---|---|
| `futr-ir` | `futr-core` / future `futr-ir` crate | All command variants, validation, JSON encode/decode, schema compatibility |
| `futr-compat` | `futr-capture` and translator APIs | Capture metadata, translator registration/selection, diagnostics |
| `futr-engine` | `futr-render`, `futr-assets`, geometry module | Transform stack, clipping, shapes, text, textures, mesh and matrix behavior |
| `futr-proxy` | Rust `futr-proxy` binary/crate | Bounded requests, multiple clients, timeouts, errors, PNG response, safe defaults |
| `futr-fabric-capture` | Rust bridge client plus optional external JVM adapter | Stable capture handoff; no JVM dependency in FUTR core |
| Gradle build and Java CI | Cargo workspace and Rust CI | Cross-platform tests, lint, docs, packaging |

## Required stages

### Stage 1 — IR and compatibility parity
- Port every Java `RenderCommand` variant.
- Preserve the existing `schema` JSON contract and add explicit compatibility
  with the newer Rust scene representation.
- Add Java-produced golden fixtures and Rust round-trip tests.
- Validate finite numbers, dimensions, command count, string and asset limits,
  transform stack balance, and invalid command parameters.

### Stage 2 — Rendering parity
- Port transform and clip stacks, fill/stroke/rounded rectangles, text layout,
  texture drawing, alpha behavior, and geometry utilities.
- Implement real font discovery, shaping, fallback, and glyph rasterization.
- Add deterministic CPU output tests and backend conformance tests.
- Keep unsupported operations explicit until implemented.

### Stage 3 — Assets and 3D foundations
- Port texture storage and bounded image decoding.
- Port vertices, indexed meshes, matrix operations, and validation.
- Add format-neutral asset interfaces and resource limits.
- Add a real 3D backend only behind a backend interface.

### Stage 4 — Rust proxy and integrations
- Port the local proxy to Rust with bounded framing, concurrency limits,
  timeouts, and safe bind defaults.
- Add a Rust bridge client and FUTRRust integration examples.
- Add external capture adapter contracts for JVM-based platforms such as Fabric.
- Keep network authentication and encryption in a dedicated, reviewed transport
  layer before supporting public remote exposure.

### Stage 5 — Retire Java
- Confirm every supported Java feature has Rust parity or a documented,
  intentional replacement.
- Run all golden, unit, integration, fuzz, and cross-platform tests.
- Remove Java modules, Gradle files, and Java CI.
- Publish Rust-only build, API, adapter, and migration documentation.

## Completion criteria

FUTR is not Rust-only until:
- no Java source or Gradle build remains in the repository;
- all supported public functionality has a Rust implementation;
- legacy scene and proxy contracts have compatibility tests;
- Rust CI passes on Linux, Windows, and macOS;
- the Rust crates build for their declared portable targets;
- platform integrations are clearly labeled as native, external-bridge, or
  unsupported;
- FUTRRust interoperability is tested against a real FUTRRust adapter, not just
  a mock peer.
