package dev.fern.futr.proxy;

import dev.fern.futr.engine.FutrFrameRenderer;
import dev.fern.futr.engine.TextureStore;
import dev.fern.futr.ir.FutrScene;
import dev.fern.futr.ir.Json;
import dev.fern.futr.ir.SceneJsonCodec;

import javax.imageio.ImageIO;
import javax.imageio.ImageReader;
import javax.imageio.stream.ImageInputStream;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketException;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Semaphore;
import java.util.concurrent.atomic.AtomicBoolean;

/** Local rendering proxy. It accepts FUTR IR, interprets it, and returns complete PNG frames. */
public final class FutrProxyServer implements AutoCloseable {
    public static final int DEFAULT_PORT = 18765;
    private static final int MAX_REQUEST_BYTES = 24 * 1024 * 1024;
    private static final int MAX_ASSET_BYTES = 4 * 1024 * 1024;
    private static final int MAX_ASSET_TOTAL = 16 * 1024 * 1024;
    private static final int MAX_ASSETS = 128;
    private static final int MAX_RESPONSE_BYTES = 16 * 1024 * 1024;

    private final InetAddress bindAddress;
    private final int port;
    private final FutrFrameRenderer renderer = new FutrFrameRenderer();
    private final ExecutorService workers = Executors.newFixedThreadPool(4);
    private final Semaphore connectionSlots = new Semaphore(8);
    private final AtomicBoolean running = new AtomicBoolean();
    private ServerSocket server;

    public FutrProxyServer(InetAddress bindAddress, int port) {
        if (port < 1 || port > 65535) throw new IllegalArgumentException("Invalid port");
        this.bindAddress = bindAddress;
        this.port = port;
    }

    public void serve() throws IOException {
        server = new ServerSocket(port, 32, bindAddress);
        running.set(true);
        System.out.println("FUTR Java render proxy listening on " + server.getInetAddress().getHostAddress() + ":" + port);
        try {
            while (running.get()) {
                Socket socket = server.accept();
                if (!connectionSlots.tryAcquire()) { socket.close(); continue; }
                workers.execute(() -> {
                    try (socket) { handle(socket); }
                    catch (IOException ignored) { }
                    finally { connectionSlots.release(); }
                });
            }
        } catch (SocketException e) {
            if (running.get()) throw e;
        } finally {
            close();
        }
    }

    private void handle(Socket socket) throws IOException {
        socket.setSoTimeout(15_000);
        var input = socket.getInputStream();
        var output = socket.getOutputStream();
        while (running.get()) {
            byte[] line = readBoundedLine(input, MAX_REQUEST_BYTES);
            if (line == null) return;
            String response;
            try {
                response = process(new String(line, StandardCharsets.UTF_8));
            } catch (Exception e) {
                response = Json.stringify(Map.of("ok", false, "error", safeMessage(e)));
            }
            output.write(response.getBytes(StandardCharsets.UTF_8));
            output.write('\n');
            output.flush();
        }
    }

    private String process(String requestJson) throws IOException {
        Map<String, Object> request = Json.object(Json.parse(requestJson));
        String operation = requireString(request, "op");
        if ("ping".equals(operation)) {
            return Json.stringify(Map.of("ok", true, "protocol", 1, "engine", "futr-java-render-proxy/0.1.0-alpha"));
        }
        if (!"render".equals(operation)) throw new IllegalArgumentException("Unknown proxy operation");

        Object rawScene = request.get("scene");
        if (!(rawScene instanceof Map<?, ?>)) throw new IllegalArgumentException("scene must be a JSON object");
        FutrScene scene = SceneJsonCodec.decode(Json.stringify(rawScene));
        TextureStore textures = decodeAssets(request.get("assets"));
        byte[] png = renderer.renderPng(scene, textures);
        if (png.length > MAX_RESPONSE_BYTES) throw new IllegalArgumentException("Rendered PNG exceeds response size limit");

        Map<String, Object> response = new LinkedHashMap<>();
        response.put("ok", true);
        response.put("protocol", 1);
        response.put("width", scene.width());
        response.put("height", scene.height());
        response.put("format", "png");
        response.put("image", Base64.getEncoder().encodeToString(png));
        return Json.stringify(response);
    }

    private static TextureStore decodeAssets(Object rawAssets) throws IOException {
        TextureStore textures = new TextureStore();
        if (rawAssets == null) return textures;
        Map<String, Object> assets = Json.object(rawAssets);
        if (assets.size() > MAX_ASSETS) throw new IllegalArgumentException("Too many texture assets");
        int total = 0;
        long totalPixels = 0;
        for (Map.Entry<String, Object> entry : assets.entrySet()) {
            if (entry.getKey().isBlank() || entry.getKey().length() > 128) throw new IllegalArgumentException("Texture asset ID length outside supported range");
            if (!(entry.getValue() instanceof String encoded)) throw new IllegalArgumentException("Texture assets must be base64 strings");
            if (encoded.length() > ((MAX_ASSET_BYTES + 2) / 3) * 4) throw new IllegalArgumentException("Texture asset too large");
            byte[] bytes;
            try { bytes = Base64.getDecoder().decode(encoded); }
            catch (IllegalArgumentException e) { throw new IllegalArgumentException("Invalid texture base64"); }
            if (bytes.length > MAX_ASSET_BYTES) throw new IllegalArgumentException("Texture asset too large");
            total += bytes.length;
            if (total > MAX_ASSET_TOTAL) throw new IllegalArgumentException("Combined texture assets exceed limit");
            BufferedImage image;
            try (ImageInputStream stream = ImageIO.createImageInputStream(new ByteArrayInputStream(bytes))) {
                if (stream == null) throw new IllegalArgumentException("Invalid texture stream");
                Iterator<ImageReader> readers = ImageIO.getImageReaders(stream);
                if (!readers.hasNext()) throw new IllegalArgumentException("Unsupported texture format for asset " + entry.getKey());
                ImageReader reader = readers.next();
                try {
                    reader.setInput(stream, true, true);
                    int width = reader.getWidth(0);
                    int height = reader.getHeight(0);
                    if (width < 1 || height < 1 || width > 4096 || height > 4096) {
                        throw new IllegalArgumentException("Texture dimensions exceed the allowed range");
                    }
                    totalPixels += (long) width * height;
                    if (totalPixels > 16_777_216L) throw new IllegalArgumentException("Combined decoded texture pixels exceed limit");
                    image = reader.read(0);
                } finally { reader.dispose(); }
            }
            if (image == null) throw new IllegalArgumentException("Could not decode texture asset " + entry.getKey());
            textures.put(entry.getKey(), image);
        }
        return textures;
    }

    private static String requireString(Map<String, Object> map, String key) {
        Object value = map.get(key);
        if (!(value instanceof String string)) throw new IllegalArgumentException(key + " must be a string");
        return string;
    }

    private static String safeMessage(Exception e) {
        String message = e.getMessage();
        if (message == null || message.isBlank()) return "Request rejected";
        return message.length() > 240 ? message.substring(0, 240) : message;
    }

    private static byte[] readBoundedLine(java.io.InputStream input, int maximum) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        while (true) {
            int value = input.read();
            if (value == -1) return bytes.size() == 0 ? null : bytes.toByteArray();
            if (value == '\n') return bytes.toByteArray();
            if (value != '\r') {
                if (bytes.size() >= maximum) throw new IOException("FUTR request exceeds maximum line size");
                bytes.write(value);
            }
        }
    }

    @Override public void close() {
        running.set(false);
        if (server != null) {
            try { server.close(); } catch (IOException ignored) { }
        }
        workers.shutdownNow();
    }
}
