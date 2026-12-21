package dev.fern.futr.engine;

/** Backend contract implemented by the Java-engine proxy's rendering backends. */
public interface RenderBackend extends AutoCloseable {
    void begin(int width, int height);
    void push();
    void pop();
    void translate(double x, double y);
    void scale(double x, double y);
    void rotate(double degrees);
    void clip(double x, double y, double width, double height);
    void fillRect(double x, double y, double width, double height, int argb);
    void strokeRect(double x, double y, double width, double height, double lineWidth, int argb);
    void fillRoundRect(double x, double y, double width, double height, double radius, int argb);
    void drawText(String text, double x, double baselineY, String fontName, double size, int argb);
    void drawTexture(String assetId, double x, double y, double width, double height);
    @Override void close();
}
