package dev.fern.futr.fabric;

import java.io.IOException;
import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Base64;
import java.util.Map;

/** Calls the FUTR renderer implemented in the native Rust library. */
public final class FutrNativeRenderer {
    private FutrNativeRenderer() {}

    public static int abiVersion() throws IOException {
        try {
            return (int) Native.ABI_VERSION.invokeExact();
        } catch (Throwable error) {
            throw new IOException("Could not call the FUTR native ABI", error);
        }
    }

    public static byte[] renderPng(String sceneJson) throws IOException {
        return renderPng(sceneJson, Map.of());
    }

    /** Assets are supplied as raw encoded image bytes, keyed by schema-1 asset ID. */
    public static byte[] renderPng(String sceneJson, Map<String, byte[]> assets) throws IOException {
        if (sceneJson == null || sceneJson.isBlank()) throw new IllegalArgumentException("sceneJson is required");
        int abi = abiVersion();
        if (abi != 1) throw new IOException("Unsupported FUTR native ABI " + abi + "; expected 1");
        byte[] scene = sceneJson.getBytes(StandardCharsets.UTF_8);
        if (scene.length > 24 * 1024 * 1024) throw new IllegalArgumentException("Scene JSON exceeds 24 MiB");
        byte[] assetJson = encodeAssets(assets);
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment sceneMemory = copyToNative(arena, scene);
            MemorySegment assetsMemory = assetJson.length == 0 ? MemorySegment.NULL : copyToNative(arena, assetJson);
            MemorySegment outputPointer = arena.allocate(ValueLayout.ADDRESS);
            MemorySegment outputLength = arena.allocate(ValueLayout.JAVA_LONG);
            outputPointer.set(ValueLayout.ADDRESS, 0, MemorySegment.NULL);
            outputLength.set(ValueLayout.JAVA_LONG, 0, 0L);

            final int status;
            try {
                status = (int) Native.RENDER_PNG.invokeExact(
                        sceneMemory, (long) scene.length,
                        assetsMemory, (long) assetJson.length,
                        outputPointer, outputLength);
            } catch (Throwable error) {
                throw new IOException("The FUTR Rust renderer call failed", error);
            }

            MemorySegment output = outputPointer.get(ValueLayout.ADDRESS, 0);
            long length = outputLength.get(ValueLayout.JAVA_LONG, 0);
            if (status != 0) {
                throw new IOException("FUTR render failed (status " + status + "): " + lastError());
            }
            if (output.equals(MemorySegment.NULL) || length < 8 || length > 16L * 1024 * 1024) {
                if (!output.equals(MemorySegment.NULL)) free(output, length);
                throw new IOException("FUTR returned an invalid PNG buffer");
            }
            try {
                return output.reinterpret(length).toArray(ValueLayout.JAVA_BYTE);
            } finally {
                free(output, length);
            }
        }
    }

    private static byte[] encodeAssets(Map<String, byte[]> assets) {
        if (assets == null || assets.isEmpty()) return new byte[0];
        if (assets.size() > 128) throw new IllegalArgumentException("At most 128 assets are allowed");
        StringBuilder json = new StringBuilder("{");
        long totalBytes = 0;
        boolean first = true;
        for (Map.Entry<String, byte[]> entry : assets.entrySet()) {
            String id = entry.getKey();
            byte[] bytes = entry.getValue();
            if (id == null || id.isBlank() || id.length() > 128 || bytes == null || bytes.length == 0 || bytes.length > 4 * 1024 * 1024) {
                throw new IllegalArgumentException("Invalid FUTR texture asset");
            }
            totalBytes += bytes.length;
            if (totalBytes > 16L * 1024 * 1024) throw new IllegalArgumentException("Combined FUTR texture assets exceed 16 MiB");
            if (!first) json.append(',');
            first = false;
            json.append('"').append(escapeJson(id)).append("\":\"");
            json.append(Base64.getEncoder().encodeToString(bytes)).append('"');
        }
        json.append('}');
        return json.toString().getBytes(StandardCharsets.UTF_8);
    }

    private static String escapeJson(String value) {
        StringBuilder escaped = new StringBuilder(value.length());
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            switch (c) {
                case '"' -> escaped.append("\\\"");
                case '\\' -> escaped.append("\\\\");
                case '\b' -> escaped.append("\\b");
                case '\f' -> escaped.append("\\f");
                case '\n' -> escaped.append("\\n");
                case '\r' -> escaped.append("\\r");
                case '\t' -> escaped.append("\\t");
                default -> {
                    if (c < 0x20) escaped.append(String.format("\\u%04x", (int) c));
                    else escaped.append(c);
                }
            }
        }
        return escaped.toString();
    }

    private static MemorySegment copyToNative(Arena arena, byte[] bytes) {
        MemorySegment memory = arena.allocate(bytes.length);
        memory.copyFrom(MemorySegment.ofArray(bytes));
        return memory;
    }

    private static String lastError() {
        try (Arena arena = Arena.ofConfined()) {
            long required = (long) Native.LAST_ERROR.invokeExact(MemorySegment.NULL, 0L);
            if (required <= 0 || required > 4096) return "No native diagnostic was provided";
            MemorySegment buffer = arena.allocate(required + 1);
            Native.LAST_ERROR.invokeExact(buffer, required + 1);
            byte[] bytes = buffer.asSlice(0, required).toArray(ValueLayout.JAVA_BYTE);
            return new String(bytes, StandardCharsets.UTF_8);
        } catch (Throwable error) {
            return "Could not read native diagnostic: " + error.getClass().getSimpleName();
        }
    }

    private static void free(MemorySegment pointer, long length) {
        try {
            Native.BUFFER_FREE.invokeExact(pointer, length);
        } catch (Throwable error) {
            throw new IllegalStateException("Could not release FUTR native output buffer", error);
        }
    }

    private static final class Native {
        private static final Linker LINKER = Linker.nativeLinker();
        private static final SymbolLookup LOOKUP = loadLibrary();

        private static final MethodHandle ABI_VERSION = LINKER.downcallHandle(
                symbol("futr_abi_version"),
                FunctionDescriptor.of(ValueLayout.JAVA_INT));
        private static final MethodHandle RENDER_PNG = LINKER.downcallHandle(
                symbol("futr_render_png"),
                FunctionDescriptor.of(ValueLayout.JAVA_INT,
                        ValueLayout.ADDRESS, ValueLayout.JAVA_LONG,
                        ValueLayout.ADDRESS, ValueLayout.JAVA_LONG,
                        ValueLayout.ADDRESS, ValueLayout.ADDRESS));
        private static final MethodHandle LAST_ERROR = LINKER.downcallHandle(
                symbol("futr_last_error"),
                FunctionDescriptor.of(ValueLayout.JAVA_LONG, ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));
        private static final MethodHandle BUFFER_FREE = LINKER.downcallHandle(
                symbol("futr_buffer_free"),
                FunctionDescriptor.ofVoid(ValueLayout.ADDRESS, ValueLayout.JAVA_LONG));

        private static SymbolLookup loadLibrary() {
            String path = System.getProperty("futr.native.library");
            if (path == null || path.isBlank()) path = System.getenv("FUTR_NATIVE_LIBRARY");
            if (path == null || path.isBlank()) {
                System.loadLibrary("futr_ffi");
            } else {
                System.load(Path.of(path).toAbsolutePath().toString());
            }
            if (ValueLayout.ADDRESS.byteSize() != Long.BYTES) {
                throw new UnsupportedOperationException("FUTR native FFM bridge currently requires a 64-bit JVM");
            }
            return SymbolLookup.loaderLookup();
        }

        private static MemorySegment symbol(String name) {
            return LOOKUP.find(name).orElseThrow(() -> new UnsatisfiedLinkError("Missing FUTR native symbol: " + name));
        }
    }
}
