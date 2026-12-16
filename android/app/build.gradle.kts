import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
}

// The app has one version, set in the Cargo workspace.
val appVersion: String = Regex("""(?m)^version = "(\d+\.\d+\.\d+)"""")
    .find(rootDir.resolve("../Cargo.toml").readText())
    ?.groupValues?.get(1)
    ?: error("No version found in Cargo.toml")
val (major, minor, patch) = appVersion.split(".").map(String::toInt)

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
    }

    buildTypes {
        release {
            isMinifyEnabled = false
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
    implementation(libs.androidx.appcompat)
    implementation(libs.androidx.core)
    implementation(libs.androidx.games.activity)
}

// --- The Rust library ---------------------------------------------------
//
// `cargoBuild` compiles crates/android for each ABI with cargo-ndk and puts
// the results where the APK picks them up as JNI libraries. It always builds
// with optimisations, also for debug APKs: the audio engine is far too slow
// without them. Cargo itself decides what needs rebuilding.

val rustAbis = providers.gradleProperty("noicenoize.abis").get().split(",").map(String::trim)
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
