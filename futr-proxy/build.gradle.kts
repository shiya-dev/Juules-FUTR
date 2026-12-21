plugins {
    `java-library`
    application
}

application { mainClass.set("dev.fern.futr.proxy.FutrProxyMain") }

dependencies {
    implementation(project(":futr-ir"))
    implementation(project(":futr-engine"))
}


tasks.register<JavaExec>("smokeTest") {
    dependsOn(tasks.testClasses)
    classpath = sourceSets["test"].runtimeClasspath
    mainClass.set("dev.fern.futr.proxy.FutrLocalSmokeTest")
    jvmArgs("-Djava.awt.headless=true")
}
