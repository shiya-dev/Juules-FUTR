package dev.fern.futr.compat;

import dev.fern.futr.ir.FutrScene;
import dev.fern.futr.ir.RenderCommand;
import dev.fern.futr.ir.SceneJsonCodec;

import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;

public final class FutrTranslatorRegistrySmokeTest {
    public static void main(String[] args) throws Exception {
        String json = SceneJsonCodec.encode(new FutrScene(32, 24, List.of(new RenderCommand.FillRect(1, 2, 3, 4, 0xff00ff00))));
        byte[] payload = json.getBytes(StandardCharsets.UTF_8);
        CaptureSource source = new CaptureSource("futr-ir-json", "1", "minecraft-java", "26.3", "fabric", "0.19.5", "example", "1.0");
        CaptureDocument document = new CaptureDocument(source, payload, Map.of("example:texture", new byte[]{1, 2, 3}));

        payload[0] = 0;
        byte[] exposed = document.payload();
        exposed[0] = 0;
        byte[] asset = document.assets().get("example:texture");
        asset[0] = 0;
        check(document.payload()[0] == '{', "payload must be defensively copied");
        check(document.assets().get("example:texture")[0] == 1, "assets must be defensively copied");

        FutrTranslatorRegistry registry = FutrTranslatorRegistry.discover(FutrTranslatorRegistrySmokeTest.class.getClassLoader());
        TranslationResult result = registry.translate(document);
        check(result.isComplete(), "built-in IR translation should be complete");
        check(result.scene().width() == 32 && result.scene().height() == 24, "scene dimensions should round-trip");
        check(result.scene().commands().size() == 1, "scene commands should round-trip");

        registry.register(new TestTranslator("test.low", 1));
        registry.register(new TestTranslator("test.high", 2));
        check(registry.findSupporting(source).get(0).id().equals("futr.builtin.ir-json"), "built-in translator should take precedence for its format");
        check(registry.findSupporting(new CaptureSource("custom-trace", "1", "custom-engine", "1", "", "", "", "")).get(0).id().equals("test.high"), "higher-priority translators should sort first");
        expectFailure(() -> registry.register(new TestTranslator("test.high", 3)), "duplicate translator IDs must be rejected");
        expectFailure(() -> new CaptureDocument(source, new byte[0], Map.of()), "empty payloads must be rejected");
        System.out.println("FUTR translator registry smoke test passed.");
    }

    private static final class TestTranslator implements FutrTranslator {
        private final String id;
        private final int priority;
        private TestTranslator(String id, int priority) { this.id = id; this.priority = priority; }
        @Override public String id() { return id; }
        @Override public int priority() { return priority; }
        @Override public boolean supports(CaptureSource source) { return source.formatId().equals("custom-trace"); }
        @Override public TranslationResult translate(CaptureDocument document) {
            return new TranslationResult(new FutrScene(1, 1, List.of()), List.of("sample.unsupported"), List.of("sample diagnostic"));
        }
    }

    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    private static void expectFailure(ThrowingRunnable action, String message) throws Exception {
        try { action.run(); } catch (IllegalArgumentException expected) { return; }
        throw new AssertionError(message);
    }

    @FunctionalInterface private interface ThrowingRunnable { void run() throws Exception; }
}
