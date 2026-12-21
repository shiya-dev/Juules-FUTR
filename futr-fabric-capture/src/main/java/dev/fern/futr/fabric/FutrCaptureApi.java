package dev.fern.futr.fabric;

import dev.fern.futr.ir.FutrScene;
import dev.fern.futr.proxy.FutrProxyClient;

import java.io.IOException;
import java.util.Map;
import java.util.Objects;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Public Java-side handoff for adapters. FUTR's automatic Minecraft render interception
 * will publish into this API in a later capture phase.
 */
public final class FutrCaptureApi {
    @FunctionalInterface
    public interface SceneAdapter<T> {
        FutrScene capture(T source) throws Exception;
    }

    private static final Map<Class<?>, SceneAdapter<?>> ADAPTERS = new ConcurrentHashMap<>();
    private static volatile FutrProxyClient proxy = new FutrProxyClient("127.0.0.1", 18765, 3000);

    private FutrCaptureApi() {}

    public static void configureProxy(String host, int port, int timeoutMillis) {
        proxy = new FutrProxyClient(Objects.requireNonNull(host), port, timeoutMillis);
    }

    public static <T> void registerAdapter(Class<T> sourceType, SceneAdapter<T> adapter) {
        ADAPTERS.put(Objects.requireNonNull(sourceType), Objects.requireNonNull(adapter));
    }

    public static FutrScene capture(Object source) throws Exception {
        Objects.requireNonNull(source, "source");
        SceneAdapter<Object> adapter = findAdapter(source.getClass());
        if (adapter == null) throw new IllegalArgumentException("No FUTR adapter registered for " + source.getClass().getName());
        return adapter.capture(source);
    }

    public static byte[] render(FutrScene scene) throws IOException {
        return proxy.renderPng(scene);
    }

    public static byte[] render(FutrScene scene, Map<String, byte[]> textureAssets) throws IOException {
        return proxy.renderPng(scene, textureAssets);
    }

    @SuppressWarnings("unchecked")
    private static SceneAdapter<Object> findAdapter(Class<?> actualType) {
        SceneAdapter<?> exact = ADAPTERS.get(actualType);
        if (exact != null) return (SceneAdapter<Object>) exact;
        Class<?> type = actualType.getSuperclass();
        while (type != null) {
            SceneAdapter<?> adapter = ADAPTERS.get(type);
            if (adapter != null) return (SceneAdapter<Object>) adapter;
            type = type.getSuperclass();
        }
        for (Class<?> contract : actualType.getInterfaces()) {
            SceneAdapter<?> adapter = ADAPTERS.get(contract);
            if (adapter != null) return (SceneAdapter<Object>) adapter;
        }
        return null;
    }
}
