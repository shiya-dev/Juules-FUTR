package dev.fern.futr.engine;

import dev.fern.futr.ir.FutrScene;

import javax.imageio.ImageIO;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;

/** Produces a complete raster frame from a FUTR scene. */
public final class FutrFrameRenderer {
    private final FutrInterpreter interpreter;

    public FutrFrameRenderer() { this(new FutrInterpreter()); }
    public FutrFrameRenderer(FutrInterpreter interpreter) { this.interpreter = interpreter; }

    public BufferedImage renderImage(FutrScene scene, TextureStore textures) {
        AwtRenderBackend backend = new AwtRenderBackend(textures);
        interpreter.execute(scene, backend);
        return backend.image();
    }

    public byte[] renderPng(FutrScene scene, TextureStore textures) {
        BufferedImage image = renderImage(scene, textures);
        try (ByteArrayOutputStream output = new ByteArrayOutputStream()) {
            if (!ImageIO.write(image, "png", output)) throw new IllegalStateException("PNG writer is unavailable");
            return output.toByteArray();
        } catch (IOException ex) {
            throw new IllegalStateException("Could not encode rendered frame", ex);
        }
    }
}
