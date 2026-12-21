package dev.fern.futr.proxy;

import dev.fern.futr.ir.FutrScene;
import dev.fern.futr.ir.Json;
import dev.fern.futr.ir.SceneJsonCodec;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.Map;

/** Small client used by Java-side capture agents to request a frame from the proxy. */
public final class FutrProxyClient {
    private final String host;
    private final int port;
    private final int timeoutMillis;

    public FutrProxyClient(String host, int port, int timeoutMillis) {
        this.host = host; this.port = port; this.timeoutMillis = timeoutMillis;
    }

    public boolean ping() throws IOException {
        Map<String, Object> request = Map.of("op", "ping");
        Map<String, Object> response = exchange(request);
        return Boolean.TRUE.equals(response.get("ok"));
    }

    public byte[] renderPng(FutrScene scene) throws IOException {
        return renderPng(scene, Map.of());
    }

    public byte[] renderPng(FutrScene scene, Map<String, byte[]> assets) throws IOException {
        Map<String, Object> request = new LinkedHashMap<>();
        request.put("op", "render");
        request.put("scene", Json.object(Json.parse(SceneJsonCodec.encode(scene))));
        if (assets != null && !assets.isEmpty()) {
            Map<String, Object> encodedAssets = new LinkedHashMap<>();
            assets.forEach((key, bytes) -> encodedAssets.put(key, Base64.getEncoder().encodeToString(bytes)));
            request.put("assets", encodedAssets);
        }
        Map<String, Object> response = exchange(request);
        if (!Boolean.TRUE.equals(response.get("ok"))) throw new IOException(String.valueOf(response.get("error")));
        if (!"png".equals(response.get("format")) || !(response.get("image") instanceof String image)) {
            throw new IOException("Proxy returned an invalid frame response");
        }
        try { return Base64.getDecoder().decode(image); }
        catch (IllegalArgumentException e) { throw new IOException("Proxy returned invalid image data", e); }
    }

    private Map<String, Object> exchange(Map<String, Object> request) throws IOException {
        try (Socket socket = new Socket()) {
            socket.connect(new InetSocketAddress(host, port), timeoutMillis);
            socket.setSoTimeout(timeoutMillis);
            var output = socket.getOutputStream();
            output.write(Json.stringify(request).getBytes(StandardCharsets.UTF_8));
            output.write('\n'); output.flush();
            ByteArrayOutputStream response = new ByteArrayOutputStream();
            while (response.size() < 24 * 1024 * 1024) {
                int next = socket.getInputStream().read();
                if (next < 0) break;
                if (next == '\n') break;
                if (next != '\r') response.write(next);
            }
            if (response.size() == 0) throw new IOException("Proxy closed without a response");
            if (response.size() >= 24 * 1024 * 1024) throw new IOException("Proxy response exceeded size limit");
            try { return Json.object(Json.parse(response.toString(StandardCharsets.UTF_8))); }
            catch (IllegalArgumentException e) { throw new IOException("Proxy returned malformed JSON", e); }
        }
    }
}
