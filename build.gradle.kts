plugins {
    id("net.fabricmc.fabric-loom") version "1.18-SNAPSHOT" apply false
}

allprojects {
    group = "dev.fern.futr"
    version = "0.3.0-alpha"
    repositories {
        mavenCentral()
        maven("https://maven.fabricmc.net/")
    }
}

subprojects {
    if (name != "futr-fabric-capture") {
        apply(plugin = "java-library")
        extensions.configure<org.gradle.api.plugins.JavaPluginExtension> {
            toolchain.languageVersion.set(JavaLanguageVersion.of(25))
        }
        tasks.withType<JavaCompile>().configureEach {
            options.encoding = "UTF-8"
            options.release.set(25)
        }
    }
}


tasks.register("smokeTest") {
    group = "verification"
    description = "Runs FUTR's dependency-light contract and proxy smoke tests."
    dependsOn(":futr-engine:smokeTest", ":futr-compat:smokeTest", ":futr-proxy:smokeTest")
}
