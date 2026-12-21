plugins {
    id("fabric-loom")
}

version = project.version
group = project.group

base { archivesName.set("futr-fabric-capture") }

loom {
    splitEnvironmentSourceSets()
    mods {
        create("futr_capture") {
            sourceSet(sourceSets.main.get())
            sourceSet(sourceSets.client.get())
        }
    }
}

dependencies {
    minecraft("com.mojang:minecraft:${property("minecraft_version")}")
    mappings(loom.officialMojangMappings())
    modImplementation("net.fabricmc:fabric-loader:${property("loader_version")}")
    include(implementation(project(":futr-ir")))
    include(implementation(project(":futr-compat")))
    include(implementation(project(":futr-engine")))
    include(implementation(project(":futr-proxy")))
}

java {
    toolchain.languageVersion.set(JavaLanguageVersion.of(25))
    withSourcesJar()
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.release.set(25)
}

processResources {
    inputs.property("version", project.version)
    filesMatching("fabric.mod.json") { expand("version" to project.version) }
}
