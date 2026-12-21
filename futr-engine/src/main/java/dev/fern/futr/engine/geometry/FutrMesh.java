package dev.fern.futr.engine.geometry;

import java.util.List;
import java.util.Objects;

/** Immutable indexed mesh. Indices are validated once before a backend receives the mesh. */
public record FutrMesh(Topology topology, List<FutrVertex> vertices, int[] indices) {
    public enum Topology { TRIANGLES, LINES, POINTS }
    public FutrMesh {
        Objects.requireNonNull(topology, "topology");
        vertices = List.copyOf(Objects.requireNonNull(vertices, "vertices"));
        indices = Objects.requireNonNull(indices, "indices").clone();
        if (vertices.isEmpty()) throw new IllegalArgumentException("Mesh must contain vertices");
        if (vertices.size() > 1_000_000 || indices.length > 3_000_000) throw new IllegalArgumentException("Mesh exceeds limits");
        if (indices.length == 0) throw new IllegalArgumentException("Indexed mesh must contain indices");
        int group = topology == Topology.TRIANGLES ? 3 : topology == Topology.LINES ? 2 : 1;
        if (indices.length % group != 0) throw new IllegalArgumentException("Index count does not match topology");
        for (int index : indices) if (index < 0 || index >= vertices.size()) throw new IllegalArgumentException("Mesh index outside vertex range");
    }
    @Override public int[] indices() { return indices.clone(); }
}
