# Build and run

## Requirements

- JDK 25 is recommended for the configured Gradle and Fabric toolchain.
- Network access may be required the first time Gradle downloads its distribution and dependencies.
- A compatible operating system with Java support.

## Check the Java installation

```bash
java -version
```

If the output reports a version older than 25, install a compatible JDK and ensure `JAVA_HOME` points to it.

## Run checks

Linux/macOS:

```bash
chmod +x gradlew
./gradlew check
```

Windows:

```bat
gradlew.bat check
```

## Run the local proxy

```bash
./gradlew :futr-proxy:run
```

Default address: `127.0.0.1:18765`.

The current alpha protocol does not authenticate clients or encrypt traffic. Keep it on loopback or inside a trusted development environment. Do not expose it directly to the internet.

## Build the optional Fabric module

```bash
./gradlew :futr-fabric-capture:build
```

This module is a capture integration shell. It does not automatically intercept every Minecraft rendering call yet.

## Common problems

### Gradle cannot download

Check DNS, network access, and whether the Gradle distribution host is reachable. The first build needs to download Gradle and project dependencies.

### Wrong Java version

Install JDK 25 and check `JAVA_HOME` and `java -version`.

### Build passes but a mod is not captured

That is expected unless a compatible capture adapter or hook exists for that mod and render path. FUTR cannot infer arbitrary runtime behavior from a mod JAR alone.
