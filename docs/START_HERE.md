# Start here

## What is FUTR?

FUTR is a Universal Translator & Renderer. It captures supported rendering data from a source application, converts it into a stable intermediate representation (IR), and renders that representation through a compatible backend.

The active core is written in Rust. The project is designed to work across applications and runtimes; it is not specific to Fern, Minecraft, Bedrock, Geyser, or one game.

## The Rust pipeline

    Source application / game / mod
                |
         source capture adapter
                |
          futr-compat
       bounded capture document
                |
        translator registry
                |
             futr-ir
         versioned scene IR
                |
           futr-engine
          CPU 2D renderer
             /      \
       futr-proxy   futr-ffi
           |           |
     other clients   thin JVM/Fabric bridge
                |
             PNG frame

- **Capture adapter:** observes supported operations in a source runtime and emits bounded data.
- **Capture document:** carries a source descriptor, payload, and named binary assets.
- **Translator:** converts a source-specific capture format into the portable scene IR.
- **IR:** the common language between source adapters and renderers.
- **Engine:** validates and executes commands using a CPU 2D raster backend.
- **Proxy:** lets another process request a render through a bounded TCP JSON-lines protocol.
- **FFI:** exposes a C ABI for embedding the Rust engine in other runtimes.

## What works in the Rust alpha?

- Schema-1 scene JSON decoding/encoding and Java-wire compatibility fixture.
- Bounded capture documents and a Rust translator trait/registry.
- A CPU 2D renderer for all documented schema-1 commands.
- Texture decoding with size limits, explicit font registration and PNG output.
- 4x4 matrix, vertex and indexed mesh data types.
- A local-first TCP proxy with ping/render operations and a Rust client.
- A C ABI that can be called by the thin Fabric/JVM bridge.

## What is still future work?

FUTR does not yet provide a GPU/3D backend, shader translation, advanced font shaping, dynamic plugin loading, automatic hooks for every game/mod, complete parity with Java2D, or secure remote streaming. The Fabric bridge is a loader entrypoint and native-call facade; source-specific game capture hooks still have to be written.

Arbitrary Java mod bytecode does not become executable in Rust merely by converting the renderer. Compatibility requires explicit adapters or a separately engineered JVM compatibility runtime.

## Build and run

See [Build and run](BUILD_AND_RUN.md) for Rust workspace, proxy, native library, and Fabric bridge commands.

## License

FUTR uses the **PolyForm Noncommercial License 1.0.0**. It permits modifications and distribution for permitted noncommercial purposes, but does not grant commercial-use rights. It is source-available, not an OSI-approved open-source license. Read the complete [LICENSE](../LICENSE) and [licensing guide](LICENSING.md).
