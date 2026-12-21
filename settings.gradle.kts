pluginManagement {
    repositories {
        maven("https://maven.fabricmc.net/")
        gradlePluginPortal()
        mavenCentral()
    }
}

rootProject.name = "futr"
include("futr-ir", "futr-compat", "futr-engine", "futr-proxy", "futr-fabric-capture")
