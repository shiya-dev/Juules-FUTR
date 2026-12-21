# futr-geometry

Platform-neutral Rust geometry primitives ported from the legacy FUTR engine.

Includes:
- validated vertices with linear RGBA and normal ranges;
- immutable indexed meshes with topology and index validation;
- column-major 4×4 matrices, transforms, multiplication, and perspective projection.

The crate has no renderer, platform, Minecraft, or GPU dependency. It is suitable for reuse by FUTR backends and external hosts.
