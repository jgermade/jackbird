// Google's mirror of Maven Central ahead of Gradle's plugin portal, for the Flutter app's builds on
// a CI runner (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 9b): Flutter's own Gradle
// build (flutter_tools/gradle) resolves `kotlin-dsl` from the portal, which sends Kotlin's
// artifacts on to Maven Central, and Central answers runners' shared addresses "429 Too Many
// Requests" at times (seen on this project's machines, 2026-12-07). The workflow copies this file
// into ~/.gradle/init.d/ beside src-tauri/android/maven-central-mirror.init.gradle.kts, which points
// each `mavenCentral()` at the mirror. Before a build's settings declare their repositories: the
// mirror first, then the portal (which settings that declare none would have had alone), then theirs.
// The portal is not asked for Android's own groups, which Google alone serves: it sends those on to
// Central too, and the Android Gradle plugin was "not found" at times (2026-12-14).
val portalMirror = uri("https://maven-central.storage-download.googleapis.com/maven2/")

beforeSettings {
    val repositories = pluginManagement.repositories
    if (repositories.isEmpty()) {
        repositories.gradlePluginPortal {
            content {
                excludeGroupByRegex("com\\.android(\\..*)?")
                excludeGroupByRegex("androidx(\\..*)?")
            }
        }
    }
    repositories.maven { url = portalMirror }
    val mirror = repositories.last()
    repositories.remove(mirror)
    repositories.add(0, mirror)
}
