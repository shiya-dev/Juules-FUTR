plugins {
    id("net.fabricmc.fabric-loom")
}

version = project.version
group = project.group

base {
    archivesName.set("futr-fabric-capture")
}

loom {
    splitEnvironmentSourceSets()
    mods {
        create("futr_capture") {
            sourceSet(sourceSets["main"])
            sourceSet(sourceSets["client"])
        }
    }
}

dependencies {
    minecraft("com.mojang:minecraft:${property("minecraft_version")}")
    implementation("net.fabricmc:fabric-loader:${property("loader_version")}")

    // The Rust engine is distributed as a native library; this mod contains only the JVM bridge.
}

java {
    toolchain.languageVersion.set(JavaLanguageVersion.of(25))
    withSourcesJar()
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.release.set(25)
}

tasks.named<org.gradle.language.jvm.tasks.ProcessResources>("processResources") {
    inputs.property("version", project.version)
    filesMatching("fabric.mod.json") {
        expand(mapOf("version" to project.version.toString()))
    }
}

tasks.register<org.gradle.api.tasks.JavaExec>("nativeBridgeSmokeTest") {
    group = "verification"
    description = "Calls the Rust cdylib through the Java FFM bridge and verifies a PNG response."
    dependsOn(tasks.named("testClasses"))
    classpath = sourceSets["test"].runtimeClasspath
    mainClass.set("dev.fern.futr.fabric.FutrNativeBridgeSmoke")
    jvmArgs("--enable-native-access=ALL-UNNAMED")
}

tasks.withType<Test>().configureEach {
    // The bridge uses a standalone JavaExec smoke test, not JUnit.
    enabled = false
}
