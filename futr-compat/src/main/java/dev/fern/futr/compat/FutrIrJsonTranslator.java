package dev.fern.futr.compat;

import dev.fern.futr.ir.FutrScene;
import dev.fern.futr.ir.SceneJsonCodec;

import java.nio.charset.StandardCharsets;
import java.util.List;

/** Built-in translator for captures that already use the versioned FUTR JSON scene format. */
public final class FutrIrJsonTranslator implements FutrTranslator {
    public static final String FORMAT_ID = "futr-ir-json";

    @Override public String id() { return "futr.builtin.ir-json"; }
    @Override public int priority() { return 1000; }
    @Override public boolean supports(CaptureSource source) {
        return FORMAT_ID.equals(source.formatId()) && "1".equals(source.formatVersion());
    }
    @Override public TranslationResult translate(CaptureDocument document) {
        String json = new String(document.payload(), StandardCharsets.UTF_8);
        FutrScene scene = SceneJsonCodec.decode(json);
        return new TranslationResult(scene, List.of(), List.of());
    }
}
