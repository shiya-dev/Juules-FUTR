# futr-assets

Bounded, platform-neutral texture storage for FUTR.

Textures use immutable shared RGBA8 byte storage. The registry validates identifiers, dimensions, byte lengths, and allocation limits before accepting an asset. The store is safe to share across threads and has no graphics API or platform dependency.


## PNG decoding

`decode_png` accepts RGBA8 PNG input and returns a validated immutable
`Texture`. It checks dimensions and decoded byte limits before allocating the
pixel buffer. Other PNG color formats are rejected explicitly; callers should
convert them to RGBA8 in their own import pipeline. Malformed PNG data is
returned as a typed decoding error.
