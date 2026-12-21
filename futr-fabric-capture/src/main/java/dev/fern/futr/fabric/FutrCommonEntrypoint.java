package dev.fern.futr.fabric;

import net.fabricmc.api.ModInitializer;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class FutrCommonEntrypoint implements ModInitializer {
    public static final Logger LOGGER = LoggerFactory.getLogger("FUTR");

    @Override
    public void onInitialize() {
        LOGGER.info("FUTR common runtime loaded. Scene schema {} is available.", dev.fern.futr.ir.FutrScene.CURRENT_SCHEMA);
    }
}
