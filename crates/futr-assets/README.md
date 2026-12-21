# futr-assets

Bounded, platform-neutral texture storage for FUTR.

Textures use immutable shared RGBA8 byte storage. The registry validates identifiers, dimensions, byte lengths, and allocation limits before accepting an asset. The store is safe to share across threads and has no graphics API or platform dependency.
