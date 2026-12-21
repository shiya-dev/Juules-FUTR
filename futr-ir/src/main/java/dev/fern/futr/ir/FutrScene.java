package dev.fern.futr.ir;

import java.util.List;
import java.util.Objects;

/** Portable scene description exchanged between capture agents and the FUTR proxy. */
public record FutrScene(int schemaVersion, int width, int height, List<RenderCommand> commands) {
    public static final int CURRENT_SCHEMA = 1;
    public static final int MAX_DIMENSION = 4096;
    public static final int MAX_COMMANDS = 100_000;

    public FutrScene {
        if (schemaVersion != CURRENT_SCHEMA) {
            throw new IllegalArgumentException("Unsupported FUTR scene schema: " + schemaVersion);
        }
        if (width < 1 || height < 1 || width > MAX_DIMENSION || height > MAX_DIMENSION) {
            throw new IllegalArgumentException("Scene dimensions must be between 1 and " + MAX_DIMENSION);
        }
        Objects.requireNonNull(commands, "commands");
        if (commands.size() > MAX_COMMANDS) {
            throw new IllegalArgumentException("Scene contains too many commands");
        }
        commands = List.copyOf(commands);
        if (commands.stream().anyMatch(Objects::isNull)) {
            throw new IllegalArgumentException("Scene commands cannot contain null");
        }
    }

    public FutrScene(int width, int height, List<RenderCommand> commands) {
        this(CURRENT_SCHEMA, width, height, commands);
    }
}
