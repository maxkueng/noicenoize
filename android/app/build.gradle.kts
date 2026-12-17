import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

// The Android app is released on its own, so it has its own version.
val appVersion: String = providers.gradleProperty("noicenoize.version").get()
val (major, minor, patch) = appVersion.split(".").map(String::toInt)

// The key that release builds are signed with comes from the environment:
// see "Releases" in CONTRIBUTING.md. Without it they come out unsigned.
val releaseKeystore: String? = providers.environmentVariable("NOICENOIZE_KEYSTORE").orNull

// The ABIs the Rust library is built for, and so the ones the APK supports.
val rustAbis = providers.gradleProperty("noicenoize.abis").get().split(",").map(String::trim)

android {
    namespace = "com.maxkueng.noicenoize"
    compileSdk = libs.versions.compileSdk.get().toInt()
    ndkVersion = libs.versions.ndk.get()

    defaultConfig {
        applicationId = "com.maxkueng.noicenoize"
        minSdk = libs.versions.minSdk.get().toInt()
        targetSdk = libs.versions.targetSdk.get().toInt()
        versionName = appVersion
        versionCode = major * 10_000 + minor * 100 + patch
        // Leave out the libraries that dependencies bring for other ABIs: a
        // device must not pick an ABI that has no Rust library.
        ndk {
            abiFilters += rustAbis
        }
    }

    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                fun env(name: String) = providers.environmentVariable(name).get()
                storeFile = file(releaseKeystore)
                storePassword = env("NOICENOIZE_KEYSTORE_PASSWORD")
                keyAlias = env("NOICENOIZE_KEY_ALIAS")
                keyPassword = env("NOICENOIZE_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            // Strip the unused nine tenths of the libraries. The default
            // rules keep what the native library calls by name.
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            signingConfig = signingConfigs.findByName("release")
        }
    }

    buildFeatures {
        compose = true
    }

    // The tests run on the development machine, with Robolectric standing in
    // for Android. ScreenshotTest draws the interface to build/screenshots.
    testOptions {
        unitTests {
            isIncludeAndroidResources = true
            all { it.systemProperty("roborazzi.test.record", "true") }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_17
    }
}

dependencies {
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.compose.foundation)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.core)
    implementation(libs.androidx.lifecycle.runtime)

    testImplementation(platform(libs.androidx.compose.bom))
    testImplementation(libs.androidx.compose.ui.test.junit4)
    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.compose)
    // The empty activity that tests put the interface in.
    debugImplementation(libs.androidx.compose.ui.test.manifest)
}

// --- The Rust library ---------------------------------------------------
//
// `cargoBuild` compiles crates/android for each ABI with cargo-ndk and puts
// the results where the APK picks them up as JNI libraries. It always builds
// with optimisations, also for debug APKs: the audio engine is far too slow
// without them. Cargo itself decides what needs rebuilding.

val rustLibs = layout.buildDirectory.dir("rustJniLibs")
val rustLibsDir = rustLibs.get().asFile

val cargoBuild = tasks.register<Exec>("cargoBuild") {
    group = "build"
    description = "Builds the Rust library for ${rustAbis.joinToString()}."
    workingDir = rootDir.resolve("..")
    environment("ANDROID_NDK_HOME", android.ndkDirectory.absolutePath)
    // Don't package libraries left over from a build for other ABIs.
    val outputDir = rustLibsDir
    doFirst { outputDir.deleteRecursively() }
    commandLine(
        listOf("cargo", "ndk") +
            rustAbis.flatMap { listOf("--target", it) } +
            listOf(
                "--platform", libs.versions.minSdk.get(),
                "--output-dir", rustLibsDir.absolutePath,
                "build", "--release", "--locked", "--package", "noicenoize-android",
            ),
    )
}

android.sourceSets["main"].jniLibs.srcDir(rustLibs)

tasks.configureEach {
    if (name.startsWith("merge") && name.endsWith("JniLibFolders")) {
        dependsOn(cargoBuild)
    }
}
