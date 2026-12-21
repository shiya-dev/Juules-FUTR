plugins { `java-library` }

dependencies {
    api(project(":futr-ir"))
}


// This module uses a standalone smoke-test entry point rather than JUnit.
tasks.named<Test>("test") {
    enabled = false
}

tasks.register<JavaExec>("smokeTest") {
    dependsOn(tasks.testClasses)
    classpath = sourceSets["test"].runtimeClasspath
    mainClass.set("dev.fern.futr.engine.geometry.GeometrySmokeTest")
    jvmArgs("-Djava.awt.headless=true")
}
