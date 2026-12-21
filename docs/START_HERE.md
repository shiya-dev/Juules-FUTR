# Start here

## What is FUTR?

FUTR stands for **Fern Universal Translator & Renderer** (the project name is independent of the Fern server). It is a compatibility layer for rendering systems.

Imagine one application draws a custom panel using its own graphics engine. Another client cannot automatically understand those drawing calls. FUTR's job is to capture the drawing intent, translate it into a common format, and render that format using a backend the second client supports.

FUTR is designed as a general platform. Minecraft is one possible source and destination, not the only use case.

## The pipeline

```text
Source application / game / mod
            |
       capture adapter
            |
     capture document
            |
    translator registry
            |
       FUTR scene IR
            |
       interpreter
            |
    rendering backend
            |
      output frame
```

- **Capture adapter:** observes supported operations in a source runtime.
- **Capture document:** carries captured operations and assets in a bounded, validated form.
- **Translator:** converts a source format into FUTR's scene representation.
- **IR:** the common language between capture adapters and renderers.
- **Interpreter:** processes the scene commands in order.
- **Backend:** draws the commands, for example using Java2D today or a future GPU renderer.
- **Proxy:** allows another process to request a render from the engine.

## What works now?

The alpha supports a limited 2D scene command set and PNG output. It also has a translator API, a local proxy, and initial 3D geometry data structures.

## What is still future work?

Automatic capture from real game renderers, shader translation, full 3D GPU rendering, game-state synchronization, and secure remote streaming are not complete.

## Suggested reading

- [Build and run](BUILD_AND_RUN.md)
- [Project structure](PROJECT_STRUCTURE.md)
- [Architecture](architecture.md)
- [IR specification](ir-spec.md)
