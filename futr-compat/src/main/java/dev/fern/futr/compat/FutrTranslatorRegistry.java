package dev.fern.futr.compat;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Objects;
import java.util.ServiceLoader;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.regex.Pattern;

/** Deterministic extension registry. Only explicitly installed Java providers are loaded. */
public final class FutrTranslatorRegistry {
    private static final Pattern ID = Pattern.compile("[a-z0-9][a-z0-9._-]{0,127}");
    private static final Comparator<FutrTranslator> ORDER = Comparator
            .comparingInt(FutrTranslator::priority).reversed()
            .thenComparing(FutrTranslator::id);

    private final CopyOnWriteArrayList<FutrTranslator> translators = new CopyOnWriteArrayList<>();

    public FutrTranslatorRegistry() {}

    public static FutrTranslatorRegistry discover() {
        ClassLoader loader = Thread.currentThread().getContextClassLoader();
        return discover(loader == null ? FutrTranslatorRegistry.class.getClassLoader() : loader);
    }

    public static FutrTranslatorRegistry discover(ClassLoader loader) {
        FutrTranslatorRegistry registry = new FutrTranslatorRegistry();
        registry.register(new FutrIrJsonTranslator());
        ClassLoader effectiveLoader = loader == null ? FutrTranslatorRegistry.class.getClassLoader() : loader;
        ServiceLoader.load(FutrTranslator.class, effectiveLoader).forEach(registry::register);
        return registry;
    }

    public void register(FutrTranslator translator) {
        Objects.requireNonNull(translator, "translator");
        String id = Objects.requireNonNull(translator.id(), "translator.id");
        if (!ID.matcher(id).matches()) throw new IllegalArgumentException("Invalid translator ID: " + id);
        for (FutrTranslator existing : translators) {
            if (existing.id().equals(id)) throw new IllegalArgumentException("Duplicate FUTR translator ID: " + id);
        }
        translators.add(translator);
    }

    public List<FutrTranslator> findSupporting(CaptureSource source) {
        Objects.requireNonNull(source, "source");
        List<FutrTranslator> matches = new ArrayList<>();
        for (FutrTranslator translator : translators) {
            if (translator.supports(source)) matches.add(translator);
        }
        matches.sort(ORDER);
        return List.copyOf(matches);
    }

    public TranslationResult translate(CaptureDocument document) throws FutrTranslationException {
        Objects.requireNonNull(document, "document");
        List<FutrTranslator> matches = findSupporting(document.source());
        if (matches.isEmpty()) {
            throw new FutrTranslationException("No FUTR translator supports source format '" + document.source().formatId() + "'");
        }
        FutrTranslator selected = matches.get(0);
        try {
            return Objects.requireNonNull(selected.translate(document), "Translator returned null: " + selected.id());
        } catch (Exception e) {
            throw new FutrTranslationException("Translator '" + selected.id() + "' failed: " + safeMessage(e), e);
        }
    }

    public List<String> translatorIds() {
        return translators.stream().map(FutrTranslator::id).sorted().toList();
    }

    private static String safeMessage(Exception exception) {
        String message = exception.getMessage();
        if (message == null || message.isBlank()) return exception.getClass().getSimpleName();
        return message.length() > 240 ? message.substring(0, 240) : message;
    }
}
