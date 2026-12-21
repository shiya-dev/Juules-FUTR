package dev.fern.futr.fabric;

import java.util.Arrays;

/** CI smoke test for the Java FFM -> Rust cdylib boundary. */
public final class FutrNativeBridgeSmoke {
    private FutrNativeBridgeSmoke() {}

    public static void main(String[] args) throws Exception {
        int abi = FutrNativeRenderer.abiVersion();
        if (abi != 1) throw new AssertionError("Expected FUTR ABI 1, got " + abi);

        String scene = "{\"schema\":1,\"width\":2,\"height\":2,\"commands\":["
                + "{\"op\":\"fillRect\",\"x\":0,\"y\":0,\"width\":2,\"height\":2,\"argb\":-1}]}";
        byte[] png = FutrNativeRenderer.renderPng(scene);
        byte[] signature = {(byte) 0x89, 80, 78, 71, 13, 10, 26, 10};
        if (png.length < signature.length || !Arrays.equals(Arrays.copyOf(png, signature.length), signature)) {
            throw new AssertionError("Rust native bridge did not return a PNG");
        }
        System.out.println("FUTR Java FFM -> Rust native bridge smoke test passed.");
    }
}
