# FUTR architecture notes

## 1. The project boundary is the rendering pipeline, not a game server

FUTR separates source capture, source translation, rendering, and delivery. Minecraft/Fabric and a future Geyser bridge are integration targets only. The same IR and proxy should be usable by other Java games, mod loaders, standalone Java applications, custom engines, and clients written in other languages.

A source integration should be a small adapter module. It observes its source runtime at supported boundaries and emits a bounded `CaptureDocument`. A translator provider converts that format into the portable FUTR scene IR. A backend renders the scene. A transport then delivers a frame or interactive session to a client.

## 2. Translator extension API

`futr-compat` defines a ServiceLoader SPI. Providers identify a stable ID, priority, and the capture formats they understand. Registry ordering is deterministic: higher priority first, then stable ID. Duplicate provider IDs are rejected.

`CaptureDocument` contains a source descriptor, bounded opaque payload, and bounded binary assets. All byte arrays are defensively copied. Source descriptors distinguish format/version from platform/version, loader/version, and optional mod metadata. This allows adapters to support combinations without making the core depend on a particular game or loader.

`TranslationResult` contains the scene plus lists of unsupported operations and diagnostic messages. A partially translated scene is allowed, but completeness is explicit. A renderer should not claim parity when source operations were dropped.

Translator providers are trusted in-process Java extensions. ServiceLoader is a plugin mechanism, not a sandbox. Untrusted plugin code must not be loaded into the render service.

## 3. One versioned intermediate representation

The IR is the shared contract between capture integrations and render backends. It currently represents 2D screen-space commands. 3D work must be added as explicit versioned operations—geometry, transforms, render passes, material state, texture/sampler state, shader parameters, lights, and animation data—not smuggled through arbitrary Java object serialization.

Schema changes need compatibility tests. Old documents must either remain readable or fail with a clear unsupported-schema message. Unknown operation behavior must be explicit; silent best-effort omission is not allowed.

## 4. Interpreter and backend boundary

The interpreter validates the IR and runs known commands against a `RenderBackend`. It enforces scene dimension, command count, coordinate, state-stack, asset count, asset byte, and decoded-pixel limits. Java2D is the current 2D backend. The geometry package is a data foundation only; it does not yet submit meshes to a GPU.

The backend boundary is where OpenGL/LWJGL, Vulkan, or another rendering implementation can be added. Each backend should advertise concrete capabilities so the translator can decide whether an operation can be reproduced, adapted, or must be reported as unsupported.

## 5. Java rendering fidelity and compatibility limits

Rendering parity needs more than a screenshot or a list of UI rectangles. Source capture must preserve transforms, clip state, texture and font resources, render layers, shaders, blending, depth, lighting, animation time, and relevant game state. Interactive controls also require an input/state bridge; pixels alone do not make a Java widget interactive.

Arbitrary Java mod bytecode cannot run in an isolated renderer merely because the mod jar is available. It depends on game classes, mod loader services, game state, GPU context, assets, and runtime hooks. FUTR's preferred route is supported capture adapters and explicit compatibility APIs. A future isolated compatibility runtime may emulate selected Java APIs, but it must document the supported subset.

## 6. Transport and network security

The current TCP JSON-lines proxy is a development transport. It binds to loopback unless remote access is explicitly enabled. The remote-bind flag is not authentication. Before exposing it to a network, implement authentication, encryption, authorization, frame/session limits, timeouts, replay protection, and lifecycle management.

Transport is deliberately separate from the source platform. A non-Java client can submit documents through the protocol without running a Java mod loader. A client bridge can consume PNG frames today and richer frame/session data after the stream protocol is designed.

## 7. Testing strategy

- IR encode/decode and schema compatibility tests.
- Translator contract tests, deterministic provider ordering, duplicate rejection, and defensive-copy tests.
- Backend pixel tests and capability conformance tests.
- Proxy protocol tests, malformed-input tests, resource exhaustion tests, and authentication tests before remote mode.
- Golden-frame tests captured from real source versions with explicit licenses for test assets.
- A compatibility matrix by platform, loader, game version, feature, and known limitation.
