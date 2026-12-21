# futr-pipeline

A small composition layer for platform capture adapters, translators, and the
portable FUTR renderer.

A platform adapter creates a bounded `CaptureDocument`. A registered
`Translator` converts it into the versioned FUTR scene IR. `CapturePipeline`
then renders that scene and returns the image together with the translator's
unsupported-operation list and diagnostics.

```rust
let mut pipeline = futr_pipeline::CapturePipeline::default();
pipeline.register(Box::new(my_platform_translator))?;
let output = pipeline.process(&capture_document)?;
let png = output.image.encode_png()?;
```

This crate contains no platform APIs, sockets, threads, or global state. It can
be embedded by desktop applications, server runtimes, command-line tools, and
WASM-compatible hosts. Platform-specific capture remains the responsibility of
adapters. Unsupported rendering is returned as an error, never replaced with
placeholder output.
