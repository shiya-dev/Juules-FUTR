package dev.fern.futr.engine.geometry;

import java.util.List;

public final class GeometrySmokeTest {
    public static void main(String[] args) {
        FutrMatrix4 transform = FutrMatrix4.translation(4, 5, 6).multiply(FutrMatrix4.scale(2, 3, 4));
        double[] point = transform.transform(1, 1, 1, 1);
        check(point[0] == 6 && point[1] == 8 && point[2] == 10 && point[3] == 1, "matrix transform");
        FutrMatrix4 projection = FutrMatrix4.perspective(Math.toRadians(70), 16.0 / 9.0, 0.1, 100);
        check(Double.isFinite(projection.get(0, 0)), "perspective projection");
        var vertex = new FutrVertex(0,0,0, 0,0, 1,1,1,1, 0,1,0);
        var mesh = new FutrMesh(FutrMesh.Topology.TRIANGLES, List.of(vertex, vertex, vertex), new int[]{0,1,2});
        check(mesh.indices().length == 3, "mesh index validation");
        expectFailure(() -> new FutrMesh(FutrMesh.Topology.TRIANGLES, List.of(vertex), new int[]{0,1,2}));
        expectFailure(() -> new FutrVertex(Double.NaN,0,0, 0,0, 1,1,1,1, 0,1,0));
        System.out.println("FUTR geometry smoke test passed.");
    }
    private static void check(boolean condition, String label) { if (!condition) throw new AssertionError(label); }
    private static void expectFailure(Runnable action) { try { action.run(); throw new AssertionError("Expected validation failure"); } catch (IllegalArgumentException expected) { } }
}
