package dev.fern.futr.fabric;

import net.fabricmc.api.ModInitializer;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class FutrCommonEntrypoint implements ModInitializer {
    public static final Logger LOGGER = LoggerFactory.getLogger("FUTR");

    @Override
    public void onInitialize() {
        try {
            int abi = FutrCaptureApi.nativeAbiVersion();
            if (abi == 1) {
                LOGGER.info("FUTR Rust native runtime loaded (ABI {}).", abi);
            } else {
                LOGGER.warn("FUTR native ABI {} is not supported; expected ABI 1.", abi);
            }
        } catch (Exception | LinkageError error) {
            LOGGER.warn("FUTR Rust native runtime is unavailable. Set -Dfutr.native.library or FUTR_NATIVE_LIBRARY to the platform library path.", error);
        }
    }
}
