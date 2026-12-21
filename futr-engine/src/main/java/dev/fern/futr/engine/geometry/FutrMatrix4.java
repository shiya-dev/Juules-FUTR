package dev.fern.futr.engine.geometry;

import java.util.Arrays;

/** Immutable 4x4 column-major matrix using column vectors, matching OpenGL conventions. */
public final class FutrMatrix4 {
    private final double[] m;

    private FutrMatrix4(double[] values) { this.m = values; }

    public static FutrMatrix4 identity() {
        return new FutrMatrix4(new double[]{1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1});
    }

    public static FutrMatrix4 of(double... values) {
        if (values.length != 16) throw new IllegalArgumentException("A 4x4 matrix requires 16 values");
        double[] copy = values.clone();
        for (double value : copy) finite(value);
        return new FutrMatrix4(copy);
    }

    public static FutrMatrix4 translation(double x, double y, double z) {
        finite(x); finite(y); finite(z);
        return of(1,0,0,0, 0,1,0,0, 0,0,1,0, x,y,z,1);
    }

    public static FutrMatrix4 scale(double x, double y, double z) {
        finite(x); finite(y); finite(z);
        return of(x,0,0,0, 0,y,0,0, 0,0,z,0, 0,0,0,1);
    }

    public static FutrMatrix4 perspective(double fovYRadians, double aspect, double near, double far) {
        finite(fovYRadians); finite(aspect); finite(near); finite(far);
        if (fovYRadians <= 0 || fovYRadians >= Math.PI || aspect <= 0 || near <= 0 || far <= near)
            throw new IllegalArgumentException("Invalid perspective projection parameters");
        double f = 1.0 / Math.tan(fovYRadians / 2.0);
        return of(f/aspect,0,0,0, 0,f,0,0, 0,0,(far+near)/(near-far),-1, 0,0,(2*far*near)/(near-far),0);
    }

    /** Returns this * right. */
    public FutrMatrix4 multiply(FutrMatrix4 right) {
        double[] out = new double[16];
        for (int col = 0; col < 4; col++) for (int row = 0; row < 4; row++) {
            double sum = 0;
            for (int k = 0; k < 4; k++) sum += m[k * 4 + row] * right.m[col * 4 + k];
            out[col * 4 + row] = sum;
        }
        return new FutrMatrix4(out);
    }

    public double[] transform(double x, double y, double z, double w) {
        finite(x); finite(y); finite(z); finite(w);
        double[] v = {x,y,z,w};
        double[] out = new double[4];
        for (int row = 0; row < 4; row++) for (int col = 0; col < 4; col++) out[row] += m[col * 4 + row] * v[col];
        return out;
    }

    public double get(int row, int column) {
        if (row < 0 || row > 3 || column < 0 || column > 3) throw new IndexOutOfBoundsException();
        return m[column * 4 + row];
    }

    public double[] toArray() { return m.clone(); }
    private static void finite(double value) { if (!Double.isFinite(value)) throw new IllegalArgumentException("Matrix values must be finite"); }

    @Override public boolean equals(Object other) { return other instanceof FutrMatrix4 matrix && Arrays.equals(m, matrix.m); }
    @Override public int hashCode() { return Arrays.hashCode(m); }
    @Override public String toString() { return "FutrMatrix4" + Arrays.toString(m); }
}
