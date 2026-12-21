# Start here

## What is FUTR?

FUTR stands for **Fern Universal Translator & Renderer**. The project name is historical: FUTR is intended to be independent of the Fern server and useful across many runtimes.

Imagine one application draws a custom panel using its own graphics engine. Another client cannot automatically understand those drawing calls. FUTR aims to capture the drawing intent, translate it into a common format, and render that format using a backend the second client supports.

Minecraft is one possible source or destination, not the only use case.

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
- **Interpreter:** processes scene commands in order.
- **Backend:** draws the commands. Java2D is the current 2D backend; a GPU renderer is future work.
- **Proxy:** lets another process request a render from the engine.

## What works now?

The alpha supports a limited 2D scene command set and PNG output. It also includes a translator API, a local proxy, and initial 3D geometry data structures. The source code is arranged into normal Gradle modules in the repository root.

## What is still future work?

Automatic capture from real game renderers, shader translation, full 3D GPU rendering, game-state synchronization, and secure remote streaming are not complete.

## License

FUTR uses the **PolyForm Noncommercial License 1.0.0**. It permits modifications and distribution for permitted noncommercial purposes. It does not grant commercial-use rights. It is source-available, not an OSI-approved open-source license. Read the complete [LICENSE](../LICENSE) and [licensing guide](LICENSING.md) before using or redistributing the project.

The old bundled archive was removed after the files were extracted into the repository. A future release archive should be generated from the arranged source tree and checked for consistent license notices. A license-file change does not retroactively revoke rights already granted under an earlier MIT distribution.

## Suggested reading

- [Build and run](BUILD_AND_RUN.md)
- [Project structure](PROJECT_STRUCTURE.md)
- [Architecture](architecture.md)
- [IR specification](ir-spec.md)
- [Adapter development](adapter-development.md)
- [File-by-file code reference](CODE_REFERENCE.md)
