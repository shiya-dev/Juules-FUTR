# Build and run

## Requirements

- JDK 25 is required by the configured Java toolchain.
- Bash, `curl`, `unzip`, and `sha256sum` are required by the included Gradle bootstrap script.
- Network access is required the first time the script downloads Gradle 9.7.1 and when Gradle resolves uncached project dependencies.

## Check the Java installation

```bash
java -version
```

The output should report Java 25. Set `JAVA_HOME` to the JDK 25 installation if multiple Java versions are installed.

## Run checks

From the repository root on Linux, macOS, Termux, WSL, or another Bash-compatible environment:

```bash
chmod +x gradlew
./gradlew check smokeTest
```

The `gradlew` script calls `scripts/bootstrap-gradle.sh`. That script downloads the pinned Gradle 9.7.1 binary distribution, verifies its SHA-256 checksum, caches it under `~/.cache/futr-gradle` by default, and then invokes Gradle.

To use a different cache directory, set `FUTR_GRADLE_CACHE`.

On native Windows, this repository does not currently include `gradlew.bat`. Use WSL/Git Bash, or install Gradle 9.6.0 and invoke `gradle check smokeTest` directly.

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

Check DNS, network access, and whether `services.gradle.org` is reachable. The first build needs to download the Gradle distribution and uncached project dependencies.

### Checksum verification fails

Do not skip the checksum check. Remove the incomplete Gradle download from the FUTR cache and retry. A checksum mismatch can indicate a corrupted or unexpected download.

### Wrong Java version

Install JDK 25 and check `JAVA_HOME` and `java -version`.

### Build passes but a mod is not captured

That is expected unless a compatible capture adapter or hook exists for that mod and render path. FUTR cannot infer arbitrary runtime behavior from a mod JAR alone.
