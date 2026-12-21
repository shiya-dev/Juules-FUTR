package dev.fern.futr.engine;

import dev.fern.futr.ir.FutrScene;
import dev.fern.futr.ir.RenderCommand;

/** Executes validated FUTR IR against a rendering backend; it never loads arbitrary mod bytecode. */
public final class FutrInterpreter {
    public static final int DEFAULT_MAX_STACK_DEPTH = 64;
    private static final double MAX_COORDINATE = 1_000_000.0;

    private final int maxStackDepth;

    public FutrInterpreter() { this(DEFAULT_MAX_STACK_DEPTH); }
    public FutrInterpreter(int maxStackDepth) {
        if (maxStackDepth < 1 || maxStackDepth > 1024) throw new IllegalArgumentException("Invalid stack limit");
        this.maxStackDepth = maxStackDepth;
    }

    public void execute(FutrScene scene, RenderBackend backend) {
        if (scene.commands().size() > FutrScene.MAX_COMMANDS) throw new IllegalArgumentException("Command limit exceeded");
        int depth = 0;
        backend.begin(scene.width(), scene.height());
        try {
            for (RenderCommand command : scene.commands()) {
                if (command instanceof RenderCommand.Push) {
                    if (++depth > maxStackDepth) throw new IllegalArgumentException("Render state stack limit exceeded");
                    backend.push();
                } else if (command instanceof RenderCommand.Pop) {
                    if (depth == 0) throw new IllegalArgumentException("Render state stack underflow");
                    backend.pop(); depth--;
                } else if (command instanceof RenderCommand.Translate c) {
                    coordinates(c.x(), c.y()); backend.translate(c.x(), c.y());
                } else if (command instanceof RenderCommand.Scale c) {
                    coordinates(c.x(), c.y()); backend.scale(c.x(), c.y());
                } else if (command instanceof RenderCommand.Rotate c) {
                    coordinates(c.degrees()); backend.rotate(c.degrees());
                } else if (command instanceof RenderCommand.ClipRect c) {
                    rect(c.x(), c.y(), c.width(), c.height()); backend.clip(c.x(), c.y(), c.width(), c.height());
                } else if (command instanceof RenderCommand.FillRect c) {
                    rect(c.x(), c.y(), c.width(), c.height()); backend.fillRect(c.x(), c.y(), c.width(), c.height(), c.argb());
                } else if (command instanceof RenderCommand.StrokeRect c) {
                    rect(c.x(), c.y(), c.width(), c.height()); coordinates(c.lineWidth());
                    if (c.lineWidth() <= 0) throw new IllegalArgumentException("Stroke width must be positive");
                    backend.strokeRect(c.x(), c.y(), c.width(), c.height(), c.lineWidth(), c.argb());
                } else if (command instanceof RenderCommand.FillRoundRect c) {
                    rect(c.x(), c.y(), c.width(), c.height()); coordinates(c.radius());
                    if (c.radius() < 0) throw new IllegalArgumentException("Corner radius cannot be negative");
                    backend.fillRoundRect(c.x(), c.y(), c.width(), c.height(), c.radius(), c.argb());
                } else if (command instanceof RenderCommand.DrawText c) {
                    coordinates(c.x(), c.baselineY(), c.size());
                    if (c.size() <= 0 || c.size() > 512) throw new IllegalArgumentException("Text size outside supported range");
                    if (c.text().length() > 16_384) throw new IllegalArgumentException("Text payload too long");
                    if (c.fontName().length() > 128) throw new IllegalArgumentException("Font name too long");
                    backend.drawText(c.text(), c.x(), c.baselineY(), c.fontName(), c.size(), c.argb());
                } else if (command instanceof RenderCommand.DrawTexture c) {
                    rect(c.x(), c.y(), c.width(), c.height());
                    if (c.assetId().isBlank() || c.assetId().length() > 128) throw new IllegalArgumentException("Texture ID length outside supported range");
                    backend.drawTexture(c.assetId(), c.x(), c.y(), c.width(), c.height());
                } else {
                    throw new IllegalArgumentException("Unsupported IR operation: " + command.getClass().getName());
                }
            }
            if (depth != 0) throw new IllegalArgumentException("Unbalanced render state stack: " + depth + " push(es) not popped");
        } finally {
            backend.close();
        }
    }

    private static void rect(double x, double y, double width, double height) {
        coordinates(x, y, width, height);
        if (width < 0 || height < 0) throw new IllegalArgumentException("Rectangle dimensions cannot be negative");
    }
    private static void coordinates(double... values) {
        for (double value : values) {
            if (!Double.isFinite(value) || Math.abs(value) > MAX_COORDINATE) {
                throw new IllegalArgumentException("Render value is non-finite or outside safe bounds");
            }
        }
    }
}
