plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// The app as Android knows it (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P7 step 9a): a
// release build is jackbird, the app Tauri's APK was, to be installed over it as its next version;
// debug and profile builds are "jackbird (Flutter)", an app of their own, so one can be tried
// beside it (a build signed with another key cannot replace it).

// The version is the app's, package.json's (pubspec.yaml's is not used): its name as it is, its
// code as Tauri makes it (major × 1,000,000 + minor × 1,000 + patch), so a release is the next
// version whichever app built the one before.
val appVersion: String =
    Regex("\"version\"\\s*:\\s*\"([^\"]+)\"")
        .find(rootProject.file("../../../package.json").readText())
        ?.groupValues
        ?.get(1) ?: error("package.json has no version")
val appVersionCode: Int =
    appVersion.substringBefore('-').split('.').map(String::toInt).let { (major, minor, patch) ->
        major * 1_000_000 + minor * 1_000 + patch
    }

// The release key, when the build is given it (phone-release.yml's secrets): the keystore's file
// and its passwords. Without it a release is signed with the debug key, as Flutter's template does.
val releaseKeystore: String? = System.getenv("ANDROID_KEYSTORE_FILE")?.takeIf(String::isNotEmpty)

android {
    namespace = "es.germade.jackbird.flutter"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "es.germade.jackbird"
        // Android 8 (API 26), not Flutter's 24: jackbird's own player (rust/src/own.rs, M0) plays
        // through AAudio, which Android has from 8 on (`libaaudio.so` is linked).
        minSdk = 26
        targetSdk = flutter.targetSdkVersion
        versionCode = appVersionCode
        versionName = appVersion
        // The launcher's name (AndroidManifest.xml).
        manifestPlaceholders["appName"] = "jackbird"
        // Impeller draws, as on any phone; the build for the emulator's check (mobile.yml, with
        // JACKBIRD_EMULATOR_SKIA=1) draws with Skia instead: Impeller took the emulator down there.
        manifestPlaceholders["enableImpeller"] =
            if (System.getenv("JACKBIRD_EMULATOR_SKIA") == "1") "false" else "true"
    }

    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
        // Flutter's plugin makes "profile" from "debug": both are the app tried beside jackbird.
        matching { it.name == "debug" || it.name == "profile" }.configureEach {
            applicationIdSuffix = ".flutter"
            manifestPlaceholders["appName"] = "jackbird (Flutter)"
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

dependencies {
    // The phone's player (PlayerChannel.kt drives it).
    implementation(project(":jackbird-player"))
}
