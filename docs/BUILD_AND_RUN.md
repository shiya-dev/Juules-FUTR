# Build and run

## Rust implementation (active)

Requirements:
- Rust 1.88 or newer.
- Cargo (installed with the stable Rust toolchain).
- Network access for the first dependency resolution.

From the repository root:

    cd rust
    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --all

Build the native library required by the Fabric bridge:

    cargo build --release -p futr-ffi

Expected library locations:
- Linux: rust/target/release/libfutr_ffi.so
- macOS: rust/target/release/libfutr_ffi.dylib
- Windows: rust/target/release/futr_ffi.dll

The JVM bridge can load the library using either the FUTR_NATIVE_LIBRARY environment variable or the -Dfutr.native.library JVM property. Alternatively, place the release output on java.library.path so System.loadLibrary can find it.

## Fabric/JVM bridge

FUTR's Fabric module is deliberately a thin JVM adapter. Fabric loads Java entrypoints; those entrypoints forward the portable schema-1 JSON and optional image assets to the Rust cdylib through Java's Foreign Function & Memory API. The translator, scene validation and renderer remain Rust-owned.

Build the bridge mod after compiling the native library:

    ./gradlew :futr-fabric-capture:build

At game launch, permit native FFM access for the unnamed Fabric mod module:

    --enable-native-access=ALL-UNNAMED

Set the native path, for example:

    -Dfutr.native.library=/absolute/path/to/libfutr_ffi.so

The Java mod can load without the native library, but native rendering calls will fail with an IOException until the matching OS/architecture library is installed. The native binary must match the host OS and CPU architecture.

## Run the Rust proxy

    cd rust
    cargo run -p futr-proxy -- --host 127.0.0.1 --port 18765

Default protocol: newline-delimited JSON over TCP, port 18765. Supported operations in protocol version 1 are ping and render. Render requests carry a schema-1 scene and optional base64-encoded image assets; successful render responses contain a PNG frame.

The proxy binds to loopback by default. Remote binding is blocked unless FUTR_ALLOW_REMOTE=true is set. That flag is not authentication. The alpha proxy has no transport encryption or client authentication; keep it on loopback or a trusted development network.

For text commands, install a system TrueType/OpenType font or set FUTR_FONT_PATH to a font file. Applications embedding the engine can register font bytes through FontStore.

## Java reference implementation (temporary)

The original Java modules remain in the repository while Rust parity is tested. The Java build is useful only for comparing historical behavior and must not be mistaken for the long-term Rust runtime:

    ./gradlew check smokeTest

The historical Java Fabric module has been reduced to a JVM native bridge; it no longer bundles the Java IR, compatibility, engine, or proxy modules.

## Troubleshooting

### Cargo cannot download a dependency
Check network access and retry. The initial workspace build resolves and downloads its Rust dependencies.

### Text rendering reports a missing font
Register a valid TTF/OTF font in FontStore, install a supported system font, or set FUTR_FONT_PATH for the proxy process.

### Proxy refuses a non-loopback address
This is intentional. Remote binding requires the explicit FUTR_ALLOW_REMOTE=true opt-in. Do not treat that opt-in as a substitute for authentication or encryption.

### Fabric reports that native access is not enabled
Add --enable-native-access=ALL-UNNAMED to the Java runtime arguments.

### Fabric cannot find futr_ffi
Set FUTR_NATIVE_LIBRARY to the absolute path of the native library, or use -Dfutr.native.library=... in the game JVM arguments. Make sure the library matches the current OS and CPU architecture.

### A mod is not automatically captured
FUTR needs a supported capture adapter or integration hook for that source renderer. A mod JAR alone is not enough to reconstruct its runtime rendering behavior.
