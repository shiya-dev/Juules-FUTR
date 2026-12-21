# FUTR scene IR — schema 1

Schema 1 is a portable 2D drawing command stream. The UTF-8 JSON document uses schema, width, height, and commands top-level properties. Each command is an object with an op discriminator.

## Example

    {
      "schema": 1,
      "width": 640,
      "height": 360,
      "commands": [
        { "op": "fillRect", "x": 0, "y": 0, "width": 640, "height": 360, "argb": -15132391 },
        { "op": "text", "text": "FUTR", "x": 24, "baselineY": 42, "font": "SansSerif", "size": 24, "argb": -1 },
        { "op": "texture", "asset": "logo", "x": 8, "y": 8, "width": 32, "height": 32 }
      ]
    }

## Operations

| Operation | Fields | Meaning |
|---|---|---|
| push / pop | — | Save and restore graphics state |
| translate | x, y | Translate screen-space coordinates |
| scale | x, y | Scale screen-space coordinates |
| rotate | degrees | Rotate around the backend's current origin |
| clip | x, y, width, height | Intersect the active clip rectangle |
| fillRect | rectangle fields, argb | Fill a rectangle |
| strokeRect | rectangle fields, lineWidth, argb | Draw a rectangle outline |
| roundRect | rectangle fields, radius, argb | Fill a rounded rectangle |
| text | text, x, baselineY, font, size, argb | Draw text at a baseline |
| texture | asset, rectangle fields | Draw a referenced image asset |

Rectangle fields are x, y, width, and height. Colors are signed 32-bit ARGB integers. The texture command references a named asset supplied separately by the capture or proxy transport.

## Limits

- Schema version: 1.
- Scene width and height: 1 through 4096 pixels.
- Command count: at most 100,000.
- Numeric values must be finite; the interpreter applies additional coordinate and geometry checks.
- Proxy texture assets are limited to 128 assets, 4 MiB per encoded asset and 16 MiB combined encoded bytes. Decoded texture area is also bounded. The CPU backend currently decodes PNG, JPEG, BMP, GIF, TIFF, WebP, DDS, OpenEXR, Farbfeld, Radiance HDR, ICO, PNM, QOI and TGA. AVIF decode is not enabled in the default build. GIF decoding for a `texture` command uses a static frame; separate bounded frame extraction is available through the engine API but schema 1 does not define animation playback.

Unknown schema versions and operation names are rejected. Schema 1 does not encode GPU state, depth, lighting, indexed mesh data, shader programs, or animation tracks. Later 3D operations require a documented schema revision or compatible extension mechanism.
