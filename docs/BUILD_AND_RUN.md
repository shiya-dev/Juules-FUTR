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
    cargo fmt --all -- --check

Run the local Rust proxy:

    cargo run -p futr-proxy -- --host 127.0.0.1 --port 18765

Default protocol: newline-delimited JSON over TCP, port 18765. Supported operations in protocol version 1 are ping and render. Render requests carry a schema-1 scene and optional base64-encoded image assets; successful render responses contain a PNG frame.

The proxy binds to loopback by default. Remote binding is blocked unless FUTR_ALLOW_REMOTE=true is set. That flag is not authentication. The alpha proxy has no transport encryption or client authentication; keep it on loopback or a trusted development network.

For text commands, install a system TrueType/OpenType font or set FUTR_FONT_PATH to a font file. Applications embedding the engine can register font bytes through FontStore.

## Java reference implementation (temporary)

The original Java modules remain in the repository while Rust parity is tested. The Java build is useful only for comparing historical behavior and must not be mistaken for the long-term Rust runtime:

    ./gradlew check smokeTest

The optional old Fabric module is a handoff API shell. It does not automatically intercept every game rendering call. It will later be replaced by a small Fabric/JVM native bridge, not by duplicating the Rust engine in Java.

## Troubleshooting

### Cargo cannot download a dependency
Check network access and retry. The initial workspace build resolves and downloads its Rust dependencies.

### Text rendering reports a missing font
Register a valid TTF/OTF font in FontStore, install a supported system font, or set FUTR_FONT_PATH for the proxy process.

### Proxy refuses a non-loopback address
This is intentional. Remote binding requires the explicit FUTR_ALLOW_REMOTE=true opt-in. Do not treat that opt-in as a substitute for authentication or encryption.

### A mod is not automatically captured
FUTR needs a supported capture adapter or integration hook for that source renderer. A mod JAR alone is not enough to reconstruct its runtime rendering behavior.
