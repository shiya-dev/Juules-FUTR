plugins {
    `java-library`
    application
}

application { mainClass.set("dev.fern.futr.proxy.FutrProxyMain") }

dependencies {
    implementation(project(":futr-ir"))
    implementation(project(":futr-engine"))
}


// This module uses a standalone smoke-test entry point rather than JUnit.
tasks.named<Test>("test") {
    enabled = false
}

tasks.register<JavaExec>("smokeTest") {
    dependsOn(tasks.testClasses)
    classpath = sourceSets["test"].runtimeClasspath
    mainClass.set("dev.fern.futr.proxy.FutrLocalSmokeTest")
    jvmArgs("-Djava.awt.headless=true")
}
