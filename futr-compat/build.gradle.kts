plugins { `java-library` }

dependencies {
    api(project(":futr-ir"))
}


tasks.register<JavaExec>("smokeTest") {
    dependsOn(tasks.testClasses)
    classpath = sourceSets["test"].runtimeClasspath
    mainClass.set("dev.fern.futr.compat.FutrTranslatorRegistrySmokeTest")
    jvmArgs("-Djava.awt.headless=true")
}
