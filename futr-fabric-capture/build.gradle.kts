plugins {
    id("fabric-loom")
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
    mappings(loom.officialMojangMappings())
    modImplementation("net.fabricmc:fabric-loader:${property("loader_version")}")

    // Bundle the platform-neutral FUTR modules in the capture mod JAR.
    include(implementation(project(":futr-ir"))!!)
    include(implementation(project(":futr-compat"))!!)
    include(implementation(project(":futr-engine"))!!)
    include(implementation(project(":futr-proxy"))!!)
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
