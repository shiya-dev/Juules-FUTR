package dev.fern.futr.engine;

import java.awt.image.BufferedImage;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/** Immutable-by-convention texture registry for one render request. */
public final class TextureStore {
    private final Map<String, BufferedImage> textures = new ConcurrentHashMap<>();

    public void put(String id, BufferedImage image) {
        if (id == null || id.isBlank()) throw new IllegalArgumentException("Texture id cannot be blank");
        if (image == null) throw new IllegalArgumentException("Texture image cannot be null");
        if (image.getWidth() < 1 || image.getHeight() < 1 || image.getWidth() > 4096 || image.getHeight() > 4096) {
            throw new IllegalArgumentException("Texture dimensions are outside the allowed range");
        }
        textures.put(id, image);
    }

    public BufferedImage get(String id) { return textures.get(id); }
    public int size() { return textures.size(); }
}
