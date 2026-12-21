package dev.fern.futr.fabric;

import net.fabricmc.api.ClientModInitializer;

public final class FutrClientEntrypoint implements ClientModInitializer {
    @Override
    public void onInitializeClient() {
        FutrCommonEntrypoint.LOGGER.info("FUTR Java capture API initialized. Automatic render-call interception is not enabled in this alpha build.");
    }
}
