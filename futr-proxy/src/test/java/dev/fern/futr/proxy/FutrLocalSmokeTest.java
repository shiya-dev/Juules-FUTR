package dev.fern.futr.proxy;

import dev.fern.futr.engine.FutrFrameRenderer;
import dev.fern.futr.engine.TextureStore;
import dev.fern.futr.ir.FutrScene;
import dev.fern.futr.ir.RenderCommand;
import dev.fern.futr.ir.SceneJsonCodec;

import javax.imageio.ImageIO;
import java.io.ByteArrayInputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.net.InetAddress;
import java.net.ServerSocket;


/** Run manually with the Gradle test runtime to verify IR round-trip and raster output. */
public final class FutrLocalSmokeTest {
    public static void main(String[] args) throws Exception {
        FutrScene scene = new FutrScene(480, 270, List.of(
                new RenderCommand.FillRect(0, 0, 480, 270, 0xFF101820),
                new RenderCommand.FillRoundRect(42, 34, 396, 202, 18, 0xFF263746),
                new RenderCommand.StrokeRect(42, 34, 396, 202, 2, 0xFF7DA6C7),
                new RenderCommand.DrawText("FUTR Java Render Proxy", 68, 88, "SansSerif", 23, 0xFFFFFFFF),
                new RenderCommand.DrawText("IR -> interpreter -> renderer", 68, 124, "SansSerif", 16, 0xFFB8D5E8),
                new RenderCommand.FillRoundRect(68, 158, 148, 38, 9, 0xFF3B7898),
                new RenderCommand.DrawText("Render active", 85, 183, "SansSerif", 14, 0xFFFFFFFF)
        ));
        FutrScene decoded = SceneJsonCodec.decode(SceneJsonCodec.encode(scene));
        if (!decoded.equals(scene)) throw new AssertionError("Scene JSON round-trip failed");
        byte[] png = new FutrFrameRenderer().renderPng(decoded, new TextureStore());
        if (args.length > 0) Files.write(Path.of(args[0]), png);
        if (png.length < 64) throw new AssertionError("PNG output unexpectedly small");
        if (ImageIO.read(new ByteArrayInputStream(png)) == null) throw new AssertionError("PNG output is invalid");
        int port;
        try (ServerSocket probe = new ServerSocket(0)) { port = probe.getLocalPort(); }
        FutrProxyServer server = new FutrProxyServer(InetAddress.getLoopbackAddress(), port);
        Thread serverThread = new Thread(() -> {
            try { server.serve(); } catch (Exception e) { throw new RuntimeException(e); }
        }, "futr-smoke-proxy");
        serverThread.setDaemon(true);
        serverThread.start();
        FutrProxyClient client = new FutrProxyClient("127.0.0.1", port, 3000);
        boolean ready = false;
        for (int i = 0; i < 30 && !ready; i++) {
            try { ready = client.ping(); } catch (Exception ignored) { Thread.sleep(100); }
        }
        if (!ready) { server.close(); throw new AssertionError("Proxy ping failed"); }
        byte[] remotePng = client.renderPng(scene);
        if (ImageIO.read(new ByteArrayInputStream(remotePng)) == null) throw new AssertionError("Proxy returned invalid PNG");
        server.close();
        serverThread.join(1000);
        System.out.println("FUTR smoke test passed: IR round-trip, local render (" + png.length + " bytes), proxy render (" + remotePng.length + " bytes).");
    }
}
