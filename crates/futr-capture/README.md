# futr-capture

Platform-neutral source metadata, bounded capture documents, and a deterministic
translator registry. Runtime-specific integrations should live in separate adapter
crates and translate captured data into `futr-core::Scene`.

The registry orders translators by descending priority, then ascending stable ID.
Duplicate IDs are rejected. Selection chooses the first translator that supports
the document source; a selected translator failure is returned directly rather than
silently falling back to a lower-priority implementation.

Limits are enforced before accepting source payloads and assets. The crate does not
execute payloads, load dynamic libraries, or claim to sandbox translators.
