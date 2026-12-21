package dev.fern.futr.engine;

import java.awt.AlphaComposite;
import java.awt.Color;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.geom.RoundRectangle2D;
import java.awt.image.BufferedImage;
import java.util.ArrayDeque;
import java.util.Deque;

/** Headless Java2D backend. This is FUTR's first executable renderer backend. */
public final class AwtRenderBackend implements RenderBackend {
    private final TextureStore textures;
    private final Deque<Graphics2D> states = new ArrayDeque<>();
    private BufferedImage target;
    private Graphics2D graphics;

    public AwtRenderBackend(TextureStore textures) { this.textures = textures; }

    @Override public void begin(int width, int height) {
        if (graphics != null) throw new IllegalStateException("Render already started");
        target = new BufferedImage(width, height, BufferedImage.TYPE_INT_ARGB);
        graphics = target.createGraphics();
        graphics.setComposite(AlphaComposite.SrcOver);
        graphics.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
        graphics.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
        graphics.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR);
    }

    public BufferedImage image() {
        if (target == null) throw new IllegalStateException("Render has not started");
        return target;
    }

    @Override public void push() {
        requireActive();
        states.push(graphics);
        graphics = (Graphics2D) graphics.create();
    }

    @Override public void pop() {
        requireActive();
        if (states.isEmpty()) throw new IllegalStateException("Graphics state stack underflow");
        graphics.dispose();
        graphics = states.pop();
    }

    @Override public void translate(double x, double y) { requireActive(); graphics.translate(x, y); }
    @Override public void scale(double x, double y) { requireActive(); graphics.scale(x, y); }
    @Override public void rotate(double degrees) { requireActive(); graphics.rotate(Math.toRadians(degrees)); }
    @Override public void clip(double x, double y, double width, double height) {
        requireActive(); graphics.clip(new java.awt.geom.Rectangle2D.Double(x, y, width, height));
    }
    @Override public void fillRect(double x, double y, double width, double height, int argb) {
        requireActive(); graphics.setColor(new Color(argb, true)); graphics.fill(new java.awt.geom.Rectangle2D.Double(x, y, width, height));
    }
    @Override public void strokeRect(double x, double y, double width, double height, double lineWidth, int argb) {
        requireActive(); graphics.setColor(new Color(argb, true));
        graphics.setStroke(new java.awt.BasicStroke((float) lineWidth));
        graphics.draw(new java.awt.geom.Rectangle2D.Double(x, y, width, height));
    }
    @Override public void fillRoundRect(double x, double y, double width, double height, double radius, int argb) {
        requireActive(); graphics.setColor(new Color(argb, true));
        graphics.fill(new RoundRectangle2D.Double(x, y, width, height, radius * 2, radius * 2));
    }
    @Override public void drawText(String text, double x, double baselineY, String fontName, double size, int argb) {
        requireActive();
        int fontSize = Math.max(1, Math.min(512, (int) Math.round(size)));
        graphics.setFont(new Font(fontName, Font.PLAIN, fontSize));
        graphics.setColor(new Color(argb, true));
        graphics.drawString(text, (float) x, (float) baselineY);
    }
    @Override public void drawTexture(String assetId, double x, double y, double width, double height) {
        requireActive();
        BufferedImage image = textures.get(assetId);
        if (image == null) throw new IllegalArgumentException("Unknown texture asset: " + assetId);
        graphics.drawImage(image, (int) Math.round(x), (int) Math.round(y),
                (int) Math.round(width), (int) Math.round(height), null);
    }

    private void requireActive() { if (graphics == null) throw new IllegalStateException("Render is not active"); }

    @Override public void close() {
        while (!states.isEmpty()) {
            if (graphics != null) graphics.dispose();
            graphics = states.pop();
        }
        if (graphics != null) graphics.dispose();
        graphics = null;
    }
}
