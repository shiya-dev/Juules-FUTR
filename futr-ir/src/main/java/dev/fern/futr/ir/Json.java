package dev.fern.futr.ir;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Minimal strict JSON codec used to keep the FUTR wire protocol dependency-free. */
public final class Json {
    private Json() {}

    public static String stringify(Object value) {
        StringBuilder out = new StringBuilder();
        write(value, out);
        return out.toString();
    }

    private static void write(Object value, StringBuilder out) {
        if (value == null) { out.append("null"); return; }
        if (value instanceof String s) {
            out.append('"');
            for (int i = 0; i < s.length(); i++) {
                char c = s.charAt(i);
                switch (c) {
                    case '"' -> out.append("\\\"");
                    case '\\' -> out.append("\\\\");
                    case '\b' -> out.append("\\b");
                    case '\f' -> out.append("\\f");
                    case '\n' -> out.append("\\n");
                    case '\r' -> out.append("\\r");
                    case '\t' -> out.append("\\t");
                    default -> { if (c < 0x20) out.append(String.format("\\u%04x", (int) c)); else out.append(c); }
                }
            }
            out.append('"');
            return;
        }
        if (value instanceof Number number) {
            if ((number instanceof Double d && !Double.isFinite(d)) || (number instanceof Float f && !Float.isFinite(f))) {
                throw new IllegalArgumentException("JSON numbers must be finite");
            }
            out.append(value); return;
        }
        if (value instanceof Boolean) { out.append(value); return; }
        if (value instanceof Map<?, ?> map) {
            out.append('{'); boolean first = true;
            for (Map.Entry<?, ?> entry : map.entrySet()) {
                if (!(entry.getKey() instanceof String key)) throw new IllegalArgumentException("JSON object keys must be strings");
                if (!first) out.append(','); first = false;
                write(key, out); out.append(':'); write(entry.getValue(), out);
            }
            out.append('}'); return;
        }
        if (value instanceof Iterable<?> items) {
            out.append('['); boolean first = true;
            for (Object item : items) { if (!first) out.append(','); first = false; write(item, out); }
            out.append(']'); return;
        }
        throw new IllegalArgumentException("Unsupported JSON value: " + value.getClass().getName());
    }

    public static Object parse(String json) {
        Parser parser = new Parser(json);
        Object value = parser.value();
        parser.space();
        if (!parser.end()) throw parser.error("Trailing data");
        return value;
    }

    @SuppressWarnings("unchecked")
    public static Map<String, Object> object(Object value) {
        if (!(value instanceof Map<?, ?> map)) throw new IllegalArgumentException("Expected JSON object");
        return (Map<String, Object>) map;
    }

    private static final class Parser {
        private final String source;
        private int pos;
        Parser(String source) { this.source = source == null ? "" : source; }
        boolean end() { return pos >= source.length(); }
        void space() { while (!end() && Character.isWhitespace(source.charAt(pos))) pos++; }
        IllegalArgumentException error(String message) { return new IllegalArgumentException(message + " at JSON offset " + pos); }

        Object value() {
            space(); if (end()) throw error("Expected value");
            return switch (source.charAt(pos)) {
                case '{' -> objectValue();
                case '[' -> arrayValue();
                case '"' -> stringValue();
                case 't' -> literal("true", Boolean.TRUE);
                case 'f' -> literal("false", Boolean.FALSE);
                case 'n' -> literal("null", null);
                default -> numberValue();
            };
        }
        Object literal(String token, Object value) {
            if (!source.startsWith(token, pos)) throw error("Invalid literal");
            pos += token.length(); return value;
        }
        Map<String, Object> objectValue() {
            pos++; space(); Map<String, Object> map = new LinkedHashMap<>();
            if (!end() && source.charAt(pos) == '}') { pos++; return map; }
            while (true) {
                space(); if (end() || source.charAt(pos) != '"') throw error("Expected object key");
                String key = stringValue(); space();
                if (end() || source.charAt(pos++) != ':') throw error("Expected ':'");
                if (map.containsKey(key)) throw error("Duplicate object key: " + key);
                map.put(key, value());
                space(); if (end()) throw error("Unclosed object");
                char c = source.charAt(pos++); if (c == '}') return map; if (c != ',') throw error("Expected ',' or '}'");
            }
        }
        List<Object> arrayValue() {
            pos++; space(); List<Object> list = new ArrayList<>();
            if (!end() && source.charAt(pos) == ']') { pos++; return list; }
            while (true) {
                list.add(value()); space(); if (end()) throw error("Unclosed array");
                char c = source.charAt(pos++); if (c == ']') return list; if (c != ',') throw error("Expected ',' or ']'");
            }
        }
        String stringValue() {
            pos++; StringBuilder out = new StringBuilder();
            while (!end()) {
                char c = source.charAt(pos++);
                if (c == '"') return out.toString();
                if (c == '\\') {
                    if (end()) throw error("Incomplete escape");
                    char e = source.charAt(pos++);
                    switch (e) {
                        case '"', '\\', '/' -> out.append(e);
                        case 'b' -> out.append('\b'); case 'f' -> out.append('\f'); case 'n' -> out.append('\n');
                        case 'r' -> out.append('\r'); case 't' -> out.append('\t');
                        case 'u' -> { if (pos + 4 > source.length()) throw error("Incomplete unicode escape");
                            try { out.append((char) Integer.parseInt(source.substring(pos, pos + 4), 16)); }
                            catch (NumberFormatException ex) { throw error("Invalid unicode escape"); } pos += 4; }
                        default -> throw error("Invalid escape");
                    }
                } else { if (c < 0x20) throw error("Control character in string"); out.append(c); }
            }
            throw error("Unclosed string");
        }
        Number numberValue() {
            int start = pos;
            if (!end() && source.charAt(pos) == '-') pos++;
            while (!end() && Character.isDigit(source.charAt(pos))) pos++;
            if (!end() && source.charAt(pos) == '.') { pos++; while (!end() && Character.isDigit(source.charAt(pos))) pos++; }
            if (!end() && (source.charAt(pos) == 'e' || source.charAt(pos) == 'E')) {
                pos++; if (!end() && (source.charAt(pos) == '+' || source.charAt(pos) == '-')) pos++;
                while (!end() && Character.isDigit(source.charAt(pos))) pos++;
            }
            if (start == pos) throw error("Invalid number");
            try { return Double.parseDouble(source.substring(start, pos)); }
            catch (NumberFormatException ex) { throw error("Invalid number"); }
        }
    }
}
