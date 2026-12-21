package dev.fern.futr.fabric;

import java.io.IOException;
import java.util.Map;
import java.util.Objects;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Thin JVM capture facade. Source adapters provide schema-1 JSON; all scene
 * validation, translation and rendering is delegated to the Rust native core.
 */
public final class FutrCaptureApi {
    @FunctionalInterface
    public interface SceneAdapter<T> {
        String capture(T source) throws Exception;
    }

    private static final Map<Class<?>, SceneAdapter<?>> ADAPTERS = new ConcurrentHashMap<>();

    private FutrCaptureApi() {}

    public static int nativeAbiVersion() throws IOException {
        return FutrNativeRenderer.abiVersion();
    }

    public static <T> void registerAdapter(Class<T> sourceType, SceneAdapter<T> adapter) {
        ADAPTERS.put(Objects.requireNonNull(sourceType), Objects.requireNonNull(adapter));
    }

    public static String capture(Object source) throws Exception {
        Objects.requireNonNull(source, "source");
        SceneAdapter<Object> adapter = findAdapter(source.getClass());
        if (adapter == null) {
            throw new IllegalArgumentException("No FUTR capture adapter registered for " + source.getClass().getName());
        }
        return Objects.requireNonNull(adapter.capture(source), "Capture adapter returned null scene JSON");
    }

    public static byte[] render(String sceneJson) throws IOException {
        return FutrNativeRenderer.renderPng(sceneJson);
    }

    public static byte[] render(String sceneJson, Map<String, byte[]> textureAssets) throws IOException {
        return FutrNativeRenderer.renderPng(sceneJson, textureAssets);
    }

    public static byte[] captureAndRender(Object source) throws Exception {
        return render(capture(source));
    }

    @SuppressWarnings("unchecked")
    private static SceneAdapter<Object> findAdapter(Class<?> actualType) {
        SceneAdapter<?> exact = ADAPTERS.get(actualType);
        if (exact != null) return (SceneAdapter<Object>) exact;
        for (Class<?> type = actualType.getSuperclass(); type != null; type = type.getSuperclass()) {
            SceneAdapter<?> adapter = ADAPTERS.get(type);
            if (adapter != null) return (SceneAdapter<Object>) adapter;
        }
        for (Class<?> contract : actualType.getInterfaces()) {
            SceneAdapter<?> adapter = ADAPTERS.get(contract);
            if (adapter != null) return (SceneAdapter<Object>) adapter;
        }
        return null;
    }
}
