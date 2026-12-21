# Developing a FUTR translator adapter

A translator is a trusted Java extension that converts one capture format into the FUTR scene IR. It should be packaged independently from FUTR core and should not make the IR depend on a game loader.

## 1. Implement the SPI

```java
public final class ExampleTranslator implements FutrTranslator {
    @Override public String id() { return "example.render-trace"; }
    @Override public int priority() { return 50; }

    @Override public boolean supports(CaptureSource source) {
        return source.formatId().equals("example-trace")
                && source.formatVersion().equals("1");
    }

    @Override public TranslationResult translate(CaptureDocument document) {
        // Decode the documented payload format and map known operations to FUTR IR.
        // Report anything not represented by the output scene.
        FutrScene scene = decodeAndTranslate(document);
        return new TranslationResult(scene, List.of(), List.of());
    }
}
```

The source format identifier and version must be stable. Use `platformId`, `loaderId`, and optional mod metadata to narrow compatibility only when the translation genuinely depends on them.

## 2. Register with ServiceLoader

Add this file to the adapter jar:

`META-INF/services/dev.fern.futr.compat.FutrTranslator`

Put the adapter implementation's fully qualified class name on its own line. FUTR discovers installed providers with `FutrTranslatorRegistry.discover()`.

The registry sorts providers by descending priority, then by translator ID. IDs must be unique. A provider should return `supports=false` for formats or versions it does not understand. The first matching provider is selected; a failed translation is reported rather than silently switching to a lower-priority implementation.

## 3. Capture document contract

`CaptureDocument` carries a `CaptureSource`, an opaque source payload, and named binary assets. The API enforces a 24 MiB payload limit, 128 assets, 4 MiB per asset, and 16 MiB combined asset bytes. Its input and output byte arrays are defensively copied.

Do not serialize native game objects, Java class instances, executable bytecode, or raw pointers into the payload. Define a versioned data format with explicit operation names and bounded fields. Keep asset IDs stable within one document.

## 4. Report partial compatibility

A translator may produce a useful partial scene, but it must report every skipped or unsupported operation through `TranslationResult.unsupportedOperations()`. Use diagnostics for lossy mappings, approximated fonts, missing resources, or runtime assumptions. An empty unsupported list means the adapter believes all source operations in the document were represented—not that every target backend renders them identically.

## 5. Trust and isolation

ServiceLoader providers run inside the FUTR process with its permissions. The SPI does not sandbox extensions. Only install adapter jars from trusted publishers. For remote or multi-tenant deployments, keep source translators out of the untrusted render worker or isolate them behind an authenticated process boundary.

## Rust translator contract

The Rust implementation exposes the platform-neutral capture contract in
`crates/futr-capture`. A Rust integration implements the `Translator` trait,
registers it with `TranslatorRegistry`, and returns a `TranslationOutput`
containing a validated `futr_core::Scene`, explicit unsupported operations, and
diagnostics.

The Rust registry sorts by descending priority and then ascending translator ID.
IDs must be unique. It selects the first matching translator and returns that
translator's error directly; it does not silently try another adapter after a
translation failure. Capture payloads and assets are bounded before translation.

This registry is an in-process trusted extension interface, not a sandbox or
dynamic plugin loader. Runtime-specific adapters and remote isolation remain
separate integration work.
