// The phone's player (E6b): Media3's ExoPlayer in a MediaSessionService, and the Tauri plugin that
// drives it. Included in the app's Gradle project by Tauri's Android build (crates/player/build.rs).
// The player without Tauri is core/ (P6 step 6, shared with the Flutter app): its sources and its
// manifest are built here with the plugin's, so Tauri's generated project needs no other module.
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

    sourceSets {
        getByName("main") {
            java.srcDir("core/src/main/java")
            manifest.srcFile("core/src/main/AndroidManifest.xml")
        }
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
    implementation("androidx.media3:media3-exoplayer:1.5.1")
    implementation("androidx.media3:media3-session:1.5.1")
    // Android's folder picker's result (E6b-D9).
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation(project(":tauri-android"))
}
