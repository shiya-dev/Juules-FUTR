package dev.fern.futr.compat;

import dev.fern.futr.ir.FutrScene;

import java.util.List;
import java.util.Objects;

/** A rendered scene plus an honest record of anything the translator could not reproduce. */
public record TranslationResult(FutrScene scene, List<String> unsupportedOperations, List<String> diagnostics) {
    public TranslationResult {
        Objects.requireNonNull(scene, "scene");
        unsupportedOperations = immutableMessages(unsupportedOperations, "unsupportedOperations");
        diagnostics = immutableMessages(diagnostics, "diagnostics");
    }

    public boolean isComplete() { return unsupportedOperations.isEmpty(); }

    private static List<String> immutableMessages(List<String> values, String field) {
        Objects.requireNonNull(values, field);
        if (values.stream().anyMatch(value -> value == null || value.isBlank() || value.length() > 512)) {
            throw new IllegalArgumentException(field + " contains an invalid message");
        }
        return List.copyOf(values);
    }
}
