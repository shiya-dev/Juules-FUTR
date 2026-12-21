# FUTRRust interoperability

FUTR and FUTRRust remain independent projects. FUTR owns the portable rendering
scene, capture adapters, translator registry, and bridge protocol. FUTRRust owns
its server lifecycle, authoritative world state, Java/Bedrock protocol frontends,
and Rust-native mod host.

The integration boundary is the futr-host crate for an in-process Rust endpoint,
backed by the lower-level futr-bridge protocol crate. Both are independent of
Minecraft, Java, Bedrock, sockets, and operating systems. A FUTRRust host can
consume futr-host as a Rust dependency; another runtime can implement the same
documented wire protocol in any language.

## Add the crate to a Rust host

For an integration build, FUTRRust can add this dependency to the server-side
adapter crate:

~~~toml
[dependencies]
futr-host = { git = "https://github.com/shiya-idle/Juules-FUTR", package = "futr-host" }
~~~

Pin a reviewed commit or release tag before using this in a production build.
The dependency is intentionally one-way: FUTRRust may depend on FUTR's host
adapter, but FUTR does not depend on FUTRRust internals. Use futr-bridge directly
only when implementing a different transport or language binding.

## Wire protocol

Each message is JSON preceded by a four-byte unsigned big-endian payload length.
The current maximum frame is 32 MiB. Receivers must reject zero-length and
oversized frames before allocating the payload.

The initial message exchange is:

1. Each peer sends Hello with its identity, supported bridge versions, supported
   scene versions, capability IDs, and maximum frame size.
2. The peers select the highest common bridge and scene versions. No overlap is
   a hard negotiation failure.
3. The accepted capability set is the intersection of both peers' advertised
   capabilities.
4. Requests use non-zero 64-bit request IDs; responses echo the same ID.

Initial operations are Ping, GetCapabilities, and RenderScene. The futr-host
crate provides a per-connection handler: it requires Hello negotiation before
requests, correlates response IDs, enforces the negotiated frame ceiling, and
renders supported rectangle scenes to PNG. Its current advertised capabilities
are scene.v1, render.rect, and render.png. The initial result
types are Pong, Capabilities, Rendered, and structured Failure. Scene data uses
the versioned futr-core model. Unknown message types, invalid scenes, invalid IDs,
malformed frames, and unsupported versions must fail closed.

## FUTRRust responsibilities

FUTRRust should keep its game runtime and packet frontends authoritative. The
bridge must not bypass player authentication, world permissions, mod permissions,
or packet validation.

A FUTRRust integration adapter should:
- expose only explicitly enabled FUTR capabilities;
- keep render/translation work off the authoritative game tick when it can block;
- bound concurrent requests, queued bytes, timeouts, and per-peer memory;
- associate requests with authenticated host-side identities;
- reject client-provided filesystem paths, executable payloads, and arbitrary class
  or native-library loading;
- return explicit unsupported-operation results rather than pretending full support;
- avoid blocking Java or Bedrock network event loops while rendering.

The `futr-pipeline` crate composes capture, translation, and rendering but does\nnot provide platform capture hooks or a remote transport. The bridge crate itself\nopens no ports and provides no authentication, encryption,
TLS, permission checks, or sandbox. For remote use, the host must provide an
authenticated and encrypted transport. Bind local-only integrations to loopback
or use an equivalent OS-restricted IPC boundary.

## Cross-platform adapter model

The wire protocol is transport-neutral and language-neutral. Implementations may
use TCP, Unix-domain sockets, Windows named pipes, stdio, or an application-owned
message transport, provided they preserve message boundaries and enforce the same
frame limits and negotiation rules. The Rust crate's stream helpers require only
Read and Write.

A runtime is compatible only for the capabilities it implements and passes
conformance tests for. "Any platform" therefore means a documented extension
contract that can be implemented on different operating systems and runtimes;
it does not mean every platform is automatically supported by this crate.

## Current integration status

The protocol and embeddable host crates establish the contract and a tested local
render endpoint. FUTRRust has not yet added the dependency or a live server
integration, and no FUTRRust runtime rendering capability is claimed as implemented.
