package dev.fern.futr.ir;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** JSON codec for schema-versioned FUTR scenes. */
public final class SceneJsonCodec {
    private SceneJsonCodec() {}

    public static String encode(FutrScene scene) {
        Map<String, Object> root = new LinkedHashMap<>();
        root.put("schema", scene.schemaVersion()); root.put("width", scene.width()); root.put("height", scene.height());
        List<Object> commands = new ArrayList<>();
        for (RenderCommand command : scene.commands()) commands.add(encodeCommand(command));
        root.put("commands", commands);
        return Json.stringify(root);
    }

    public static FutrScene decode(String json) {
        Map<String, Object> root = Json.object(Json.parse(json));
        int schema = integer(root, "schema");
        int width = integer(root, "width");
        int height = integer(root, "height");
        Object raw = root.get("commands");
        if (!(raw instanceof List<?> list)) throw new IllegalArgumentException("commands must be an array");
        if (list.size() > FutrScene.MAX_COMMANDS) throw new IllegalArgumentException("Too many commands");
        List<RenderCommand> commands = new ArrayList<>(list.size());
        for (Object item : list) commands.add(decodeCommand(Json.object(item)));
        return new FutrScene(schema, width, height, commands);
    }

    private static Map<String, Object> encodeCommand(RenderCommand c) {
        Map<String, Object> m = new LinkedHashMap<>();
        if (c instanceof RenderCommand.Push) m.put("op", "push");
        else if (c instanceof RenderCommand.Pop) m.put("op", "pop");
        else if (c instanceof RenderCommand.Translate v) { m.put("op", "translate"); m.put("x", v.x()); m.put("y", v.y()); }
        else if (c instanceof RenderCommand.Scale v) { m.put("op", "scale"); m.put("x", v.x()); m.put("y", v.y()); }
        else if (c instanceof RenderCommand.Rotate v) { m.put("op", "rotate"); m.put("degrees", v.degrees()); }
        else if (c instanceof RenderCommand.ClipRect v) { m.put("op", "clip"); rect(m, v.x(), v.y(), v.width(), v.height()); }
        else if (c instanceof RenderCommand.FillRect v) { m.put("op", "fillRect"); rect(m, v.x(), v.y(), v.width(), v.height()); m.put("argb", v.argb()); }
        else if (c instanceof RenderCommand.StrokeRect v) { m.put("op", "strokeRect"); rect(m, v.x(), v.y(), v.width(), v.height()); m.put("lineWidth", v.lineWidth()); m.put("argb", v.argb()); }
        else if (c instanceof RenderCommand.FillRoundRect v) { m.put("op", "roundRect"); rect(m, v.x(), v.y(), v.width(), v.height()); m.put("radius", v.radius()); m.put("argb", v.argb()); }
        else if (c instanceof RenderCommand.DrawText v) { m.put("op", "text"); m.put("text", v.text()); m.put("x", v.x()); m.put("baselineY", v.baselineY()); m.put("font", v.fontName()); m.put("size", v.size()); m.put("argb", v.argb()); }
        else if (c instanceof RenderCommand.DrawTexture v) { m.put("op", "texture"); m.put("asset", v.assetId()); rect(m, v.x(), v.y(), v.width(), v.height()); }
        else throw new IllegalArgumentException("Unknown command type: " + c.getClass().getName());
        return m;
    }

    private static RenderCommand decodeCommand(Map<String, Object> m) {
        String op = string(m, "op");
        return switch (op) {
            case "push" -> new RenderCommand.Push();
            case "pop" -> new RenderCommand.Pop();
            case "translate" -> new RenderCommand.Translate(number(m, "x"), number(m, "y"));
            case "scale" -> new RenderCommand.Scale(number(m, "x"), number(m, "y"));
            case "rotate" -> new RenderCommand.Rotate(number(m, "degrees"));
            case "clip" -> new RenderCommand.ClipRect(number(m, "x"), number(m, "y"), number(m, "width"), number(m, "height"));
            case "fillRect" -> new RenderCommand.FillRect(number(m, "x"), number(m, "y"), number(m, "width"), number(m, "height"), integer(m, "argb"));
            case "strokeRect" -> new RenderCommand.StrokeRect(number(m, "x"), number(m, "y"), number(m, "width"), number(m, "height"), number(m, "lineWidth"), integer(m, "argb"));
            case "roundRect" -> new RenderCommand.FillRoundRect(number(m, "x"), number(m, "y"), number(m, "width"), number(m, "height"), number(m, "radius"), integer(m, "argb"));
            case "text" -> new RenderCommand.DrawText(string(m, "text"), number(m, "x"), number(m, "baselineY"), string(m, "font"), number(m, "size"), integer(m, "argb"));
            case "texture" -> new RenderCommand.DrawTexture(string(m, "asset"), number(m, "x"), number(m, "y"), number(m, "width"), number(m, "height"));
            default -> throw new IllegalArgumentException("Unsupported FUTR operation: " + op);
        };
    }

    private static void rect(Map<String, Object> m, double x, double y, double w, double h) {
        m.put("x", x); m.put("y", y); m.put("width", w); m.put("height", h);
    }
    private static String string(Map<String, Object> m, String key) {
        Object value = m.get(key); if (!(value instanceof String s)) throw new IllegalArgumentException(key + " must be a string"); return s;
    }
    private static double number(Map<String, Object> m, String key) {
        Object value = m.get(key); if (!(value instanceof Number n)) throw new IllegalArgumentException(key + " must be numeric");
        double d = n.doubleValue(); if (!Double.isFinite(d)) throw new IllegalArgumentException(key + " must be finite"); return d;
    }
    private static int integer(Map<String, Object> m, String key) {
        double d = number(m, key); if (d != Math.rint(d) || d < Integer.MIN_VALUE || d > Integer.MAX_VALUE) throw new IllegalArgumentException(key + " must be a 32-bit integer"); return (int) d;
    }
}
