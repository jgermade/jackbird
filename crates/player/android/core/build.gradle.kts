// The phone's player without a host (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P6 step 6):
// Media3's ExoPlayer in a MediaSessionService (PlayerService), the USB DAC's bit-perfect output
// (BitPerfect), the folders chosen in Android's picker (Folders), and PhonePlayer, which drives the
// player for whichever app holds it. Two hosts use it: Tauri's plugin (../, whose module builds
// these sources with its own, so Tauri's generated Gradle project needs no other module) and the
// Flutter app's (apps/flutter/android, which includes this module as `:jackbird-player`).
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "es.germade.jackbird.player"
    compileSdk = 36

    defaultConfig {
        minSdk = 24
        consumerProguardFiles("consumer-rules.pro")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

dependencies {
    api("androidx.media3:media3-exoplayer:1.5.1")
    api("androidx.media3:media3-session:1.5.1")
    // ContextCompat (PlayerService's receiver); the version appcompat 1.7.1 brings Tauri's build.
    implementation("androidx.core:core:1.13.0")
}
