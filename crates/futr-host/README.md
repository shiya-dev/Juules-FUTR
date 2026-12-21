# futr-host

Embeddable, per-connection bridge handler for server runtimes and desktop
applications. It handles bridge negotiation, enforces that requests follow the
handshake, answers ping/capability queries, and renders supported scene commands
to PNG.

The embedding application owns sockets or IPC, authentication, authorization,
timeouts, concurrency limits, and connection shutdown. Create one FutrHost per
peer connection. Do not run rendering synchronously on a latency-sensitive game
tick or network event loop.

Current advertised capabilities are scene.v1, render.rect, and render.png.
Text is deliberately not advertised: the current renderer returns an explicit
unsupported-operation failure for text commands until real shaping and font
rasterization are available.

See docs/FUTRRUST_INTEGRATION.md for the FUTRRust dependency and integration
boundary.
