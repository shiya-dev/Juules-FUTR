package dev.fern.futr.fabric;

import net.fabricmc.api.ClientModInitializer;

public final class FutrClientEntrypoint implements ClientModInitializer {
    @Override
    public void onInitializeClient() {
        FutrCommonEntrypoint.LOGGER.info("FUTR client capture facade initialized. Register source adapters through FutrCaptureApi.");
    }
}
