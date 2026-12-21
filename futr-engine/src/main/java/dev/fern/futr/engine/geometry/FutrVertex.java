package dev.fern.futr.engine.geometry;

/** Canonical vertex payload before backend-specific packing. Color is linear RGBA in [0,1]. */
public record FutrVertex(
        double x, double y, double z,
        double u, double v,
        double red, double green, double blue, double alpha,
        double normalX, double normalY, double normalZ
) {
    public FutrVertex {
        finite(x, y, z, u, v, red, green, blue, alpha, normalX, normalY, normalZ);
        range(red); range(green); range(blue); range(alpha);
        if (Math.abs(normalX) > 1 || Math.abs(normalY) > 1 || Math.abs(normalZ) > 1)
            throw new IllegalArgumentException("Normal components must be in [-1,1]");
    }
    private static void finite(double... values) { for (double v : values) if (!Double.isFinite(v)) throw new IllegalArgumentException("Vertex values must be finite"); }
    private static void range(double v) { if (v < 0 || v > 1) throw new IllegalArgumentException("Vertex color components must be in [0,1]"); }
}
