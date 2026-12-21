package dev.fern.futr.compat;

import java.util.Objects;
import java.util.regex.Pattern;

/** Identifies the format and runtime that produced a capture document. */
public record CaptureSource(
        String formatId,
        String formatVersion,
        String platformId,
        String platformVersion,
        String loaderId,
        String loaderVersion,
        String modId,
        String modVersion) {

    private static final Pattern ID = Pattern.compile("[a-z0-9][a-z0-9._-]{0,127}");

    public CaptureSource {
        formatId = requireId(formatId, "formatId");
        formatVersion = requireText(formatVersion, "formatVersion", 64);
        platformId = requireId(platformId, "platformId");
        platformVersion = optionalText(platformVersion, 64);
        loaderId = optionalId(loaderId, "loaderId");
        loaderVersion = optionalText(loaderVersion, 64);
        modId = optionalId(modId, "modId");
        modVersion = optionalText(modVersion, 64);
    }

    private static String requireId(String value, String field) {
        Objects.requireNonNull(value, field);
        if (!ID.matcher(value).matches()) throw new IllegalArgumentException(field + " must be a lowercase namespaced identifier");
        return value;
    }

    private static String optionalId(String value, String field) {
        return value == null || value.isBlank() ? "" : requireId(value, field);
    }

    private static String requireText(String value, String field, int max) {
        Objects.requireNonNull(value, field);
        if (value.isBlank() || value.length() > max) throw new IllegalArgumentException(field + " is blank or too long");
        return value;
    }

    private static String optionalText(String value, int max) {
        if (value == null || value.isBlank()) return "";
        if (value.length() > max) throw new IllegalArgumentException("Optional version text is too long");
        return value;
    }
}
