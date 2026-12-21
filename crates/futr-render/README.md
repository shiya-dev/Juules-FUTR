# futr-render

A deterministic CPU raster backend for FUTR scenes.

Current support:
- RGBA image buffers.
- Solid rectangle drawing with clipping.
- Straight-alpha source-over compositing.
- Explicit errors for unsupported text commands.

Text is deliberately not approximated. Proper Unicode shaping, bidirectional layout,
font fallback, glyph rasterization, and complex-script handling are a separate
pipeline and will be added with dedicated tests.

Run with `cargo test --workspace`.
