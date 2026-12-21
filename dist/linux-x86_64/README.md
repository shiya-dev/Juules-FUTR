# FUTR Rust alpha — Linux x86_64

Version: 0.3.0-alpha

This package contains the Rust-native FUTR proxy and the native library used by the Java/Fabric bridge. It was built and smoke-tested on the Ubuntu Linux x86_64 GitHub Actions runner.

## Files

- `futr-proxy` — TCP JSON-lines rendering proxy executable.
- `libfutr_ffi.so` — native C ABI library.
- `futr.h` — C header for the native ABI.
- `LICENSE` — PolyForm Noncommercial 1.0.0 license.
- `THIRD_PARTY_NOTICES.md` — third-party dependency and asset licensing notes.

## Run the proxy

Make the executable available, then:

```sh
chmod +x ./futr-proxy
./futr-proxy --help
./futr-proxy --host 127.0.0.1 --port 18765
```

The proxy listens on loopback by default. Its alpha protocol has no authentication or encryption. Do not expose it directly to the public internet. Setting `FUTR_ALLOW_REMOTE=true` only enables a non-loopback bind; it does not secure the service.

For text commands, set `FUTR_FONT_PATH` to a valid TrueType/OpenType font file or install a supported system font.

## Use the native library from Java/Fabric

Run the Java 25 process with native FFM access enabled:

```text
--enable-native-access=ALL-UNNAMED
-Dfutr.native.library=/absolute/path/to/libfutr_ffi.so
```

The Fabric bridge is only a JVM-loaded adapter. Scene validation and rendering execute in Rust. The native library must match the host OS and CPU architecture.

The C ABI declarations and buffer ownership contract are in `futr.h`. Any buffer returned by `futr_render_png` must be released with `futr_buffer_free`, using the exact pointer and length pair returned by the call.

## Supported scope

This is an alpha package for Linux x86_64. It supports schema-1 2D scenes, PNG output, and the version-1 local proxy protocol. It is not a GPU/3D renderer, does not translate shaders, and does not automatically capture every game or mod. The text renderer does not yet implement full complex-script shaping.

See the repository's `rust/README.md`, `docs/RUST_MIGRATION.md`, and `docs/BUILD_AND_RUN.md` for the complete architecture and limitations.
