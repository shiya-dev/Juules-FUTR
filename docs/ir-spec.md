# FUTR scene IR — schema 1

Schema 1 is a portable 2D drawing command stream. It is deliberately smaller than the full renderer target. The JSON format is UTF-8 and uses the `schema`, `width`, `height`, and `commands` top-level properties.

## Example

```json
{
  "schema": 1,
  "width": 640,
  "height": 360,
  "commands": [
    { "op": "fillRect", "x": 0, "y": 0, "width": 640, "height": 360, "argb": -15132391 },
    { "op": "text", "text": "FUTR", "x": 24, "baselineY": 42, "font": "SansSerif", "size": 24, "argb": -1 }
  ]
}
```

## Operations

| Operation | Meaning |
|---|---|
| `push` / `pop` | Save and restore graphics state |
| `translate` | Translate screen-space coordinates |
| `scale` | Scale screen-space coordinates |
| `rotate` | Rotate around the backend's current origin |
| `clip` | Intersect the active clip rectangle |
| `fillRect` | Fill an axis-aligned rectangle |
| `strokeRect` | Draw a rectangle outline |
| `roundRect` | Fill a rounded rectangle |
| `text` | Draw text at a baseline using a named font and size |
| `texture` | Draw a referenced texture asset |

## Limits

- Schema version: `1`.
- Scene width and height: `1` through `4096` pixels.
- Command count: at most `100,000`.
- Numeric fields must be finite and are additionally range-checked by the interpreter.
- Texture asset limits are documented in the proxy and `CaptureDocument` API.

Unknown schemas and operations are rejected rather than guessed. Later 3D operations will require a documented schema revision or a compatible extension mechanism. Schema 1 does not encode GPU state, depth, lighting, mesh data, shader programs, or animation tracks.
