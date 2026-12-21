package dev.fern.futr.compat;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;

/** Bounded, immutable source payload plus binary assets. Payload format is selected by CaptureSource.formatId. */
public final class CaptureDocument {
    public static final int MAX_PAYLOAD_BYTES = 24 * 1024 * 1024;
    public static final int MAX_ASSET_COUNT = 128;
    public static final int MAX_ASSET_BYTES = 4 * 1024 * 1024;
    public static final int MAX_TOTAL_ASSET_BYTES = 16 * 1024 * 1024;

    private final CaptureSource source;
    private final byte[] payload;
    private final Map<String, byte[]> assets;

    public CaptureDocument(CaptureSource source, byte[] payload, Map<String, byte[]> assets) {
        this.source = Objects.requireNonNull(source, "source");
        Objects.requireNonNull(payload, "payload");
        if (payload.length == 0 || payload.length > MAX_PAYLOAD_BYTES) {
            throw new IllegalArgumentException("Capture payload must be between 1 byte and 24 MiB");
        }
        this.payload = payload.clone();
        Objects.requireNonNull(assets, "assets");
        if (assets.size() > MAX_ASSET_COUNT) throw new IllegalArgumentException("Too many capture assets");
        Map<String, byte[]> copied = new LinkedHashMap<>();
        long total = 0;
        for (Map.Entry<String, byte[]> entry : assets.entrySet()) {
            String id = Objects.requireNonNull(entry.getKey(), "asset id");
            byte[] bytes = Objects.requireNonNull(entry.getValue(), "asset bytes");
            if (id.isBlank() || id.length() > 128) throw new IllegalArgumentException("Asset ID length outside supported range");
            if (bytes.length == 0 || bytes.length > MAX_ASSET_BYTES) throw new IllegalArgumentException("Asset size outside supported range: " + id);
            total += bytes.length;
            if (total > MAX_TOTAL_ASSET_BYTES) throw new IllegalArgumentException("Combined asset data exceeds 16 MiB");
            copied.put(id, bytes.clone());
        }
        this.assets = Collections.unmodifiableMap(copied);
    }

    public CaptureSource source() { return source; }
    public byte[] payload() { return payload.clone(); }

    /** Returns a fresh defensive copy so callers cannot mutate this document's assets. */
    public Map<String, byte[]> assets() {
        Map<String, byte[]> copy = new LinkedHashMap<>();
        assets.forEach((id, bytes) -> copy.put(id, bytes.clone()));
        return Collections.unmodifiableMap(copy);
    }
}
