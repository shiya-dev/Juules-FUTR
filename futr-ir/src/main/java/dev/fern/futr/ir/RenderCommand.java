package dev.fern.futr.ir;

import java.util.Objects;

/** A deliberately small, versioned set of rendering operations understood by FUTR. */
public sealed interface RenderCommand permits RenderCommand.Push, RenderCommand.Pop,
        RenderCommand.Translate, RenderCommand.Scale, RenderCommand.Rotate,
        RenderCommand.ClipRect, RenderCommand.FillRect, RenderCommand.StrokeRect,
        RenderCommand.FillRoundRect, RenderCommand.DrawText, RenderCommand.DrawTexture {

    record Push() implements RenderCommand {}
    record Pop() implements RenderCommand {}
    record Translate(double x, double y) implements RenderCommand {}
    record Scale(double x, double y) implements RenderCommand {}
    record Rotate(double degrees) implements RenderCommand {}
    record ClipRect(double x, double y, double width, double height) implements RenderCommand {}
    record FillRect(double x, double y, double width, double height, int argb) implements RenderCommand {}
    record StrokeRect(double x, double y, double width, double height, double lineWidth, int argb) implements RenderCommand {}
    record FillRoundRect(double x, double y, double width, double height, double radius, int argb) implements RenderCommand {}
    record DrawText(String text, double x, double baselineY, String fontName, double size, int argb) implements RenderCommand {
        public DrawText {
            Objects.requireNonNull(text, "text");
            fontName = fontName == null || fontName.isBlank() ? "SansSerif" : fontName;
        }
    }
    record DrawTexture(String assetId, double x, double y, double width, double height) implements RenderCommand {
        public DrawTexture { Objects.requireNonNull(assetId, "assetId"); }
    }
}
