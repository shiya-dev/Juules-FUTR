package dev.fern.futr.compat;

/** Service-provider interface for source formats, game runtimes, loaders, and mod-specific translators. */
public interface FutrTranslator {
    /** Stable, lowercase identifier unique within one FUTR runtime. */
    String id();

    /** Higher priority translators are considered first. */
    default int priority() { return 0; }

    /** Return true only when this translator understands the source format and version. */
    boolean supports(CaptureSource source);

    /** Translate the bounded capture document into the portable FUTR scene model. */
    TranslationResult translate(CaptureDocument document) throws Exception;
}
