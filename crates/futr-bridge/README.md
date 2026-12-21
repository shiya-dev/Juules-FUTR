# futr-bridge

A platform-neutral, versioned interoperability protocol for FUTR hosts and
adapters. It has no socket, operating-system, game, JVM, or runtime dependency.
Any host can carry its length-prefixed JSON frames over TCP, a local pipe, stdio,
a message queue, or another reliable byte stream.

The protocol includes peer/version negotiation, capability discovery, request
correlation, ping, scene submission, and typed render responses. Frames are
bounded and validated before use. The crate does not open ports, provide TLS,
authenticate peers, or sandbox extensions; the host must provide those controls.

FUTRRust integration guidance is in docs/FUTRRUST_INTEGRATION.md.
