# Working on NoiceNoize

For changing NoiceNoize and for making releases. Installing, using and building it are covered in the [README](README.md).

## Code layout

A Cargo workspace. The sound and everything around it is shared; each platform has its own interface on top, built with what is native there:

| | |
|---|---|
| `crates/dsp` | The signal chain. Plain math: no audio devices, files or interface. |
| `crates/core` | The app without an interface: audio output, presets, settings, WAV export, and the analysis behind the visuals. |
| `crates/desktop` | The Linux program. Its interface is [egui](https://github.com/emilk/egui). |
| `crates/android` | The Android native library: `crates/core`, with the requests the Kotlin side can make of it. |
| `android/` | The Android app. Its interface is Kotlin with Jetpack Compose and Material 3. |
| `packaging/` | The Linux release build (AppImage and tarball) and the license notices. |

The video export (`crates/desktop/src/video`) uses neither a window nor a sound device: it renders a loop with `noicenoize_core::export::render`, feeds it to the same analysis and painters the app uses, and paints with egui into memory. The thumbnail (`thumbnail.rs`) is measured from that same loop and drawn pixel by pixel; only its words go through egui. `noicenoize export-cover` (`cover.rs`) draws several presets as one landscape and borrows the thumbnail's lettering and grime.

An interface drives a `Session` (`crates/core/src/session.rs`): it edits the session's settings, and the session sees to the sound, the presets and saving. On Android the Kotlin side does this through JSON requests (`crates/android/src/bridge.rs`), each answered with the state to show.

Built with [cpal](https://github.com/RustAudio/cpal) for audio, [egui](https://github.com/emilk/egui) for the desktop interface and [Jetpack Compose](https://developer.android.com/compose) for the Android one.

## Building and testing

The README's [Building from source](README.md#building-from-source) has what you need installed and the build commands for both platforms. On top of that:

```sh
cargo test --workspace                        # all the Rust, including the Android bridge
(cd android && ./gradlew testDebugUnitTest)   # the Kotlin side, without a phone
```

To regenerate the desktop screenshot, run `NOICENOIZE_SCREENSHOT=docs/screenshot.png noicenoize --play`. It plays for 35 seconds, saves the window and quits. The Android pictures in the README are drawn by `ScreenshotTest` with a made-up spectrum: `./gradlew testDebugUnitTest` puts them in `app/build/screenshots`.

While sound plays on Android, a foreground service (`PlaybackService`) keeps the app alive in the background. The sound belongs to the app's process, not to its screen. The app asks for audio focus only while *Quieten other apps* is on. Settings are kept in the app's private storage.

## Before pushing

CI runs these, and fails on any warning:

```sh
cargo fmt --all --check
cargo clippy --workspace --release --all-targets --locked -- -D warnings
cargo test --workspace --release --locked
cargo ndk --target arm64-v8a clippy --release --locked -p noicenoize-android -- -D warnings
(cd android && ./gradlew testDebugUnitTest assembleDebug)
```

Names: the app is called NoiceNoize wherever people read it; programs, packages, files and identifiers are `noicenoize`.

## Making a release

How releases are numbered and named is in the README's [Releases](README.md#releases). Making one is pushing a tag; GitHub Actions does the rest. The Linux program and the Android app are released separately.

**Linux.** Pushing a `v*` tag that matches the version in the root `Cargo.toml` makes GitHub Actions run the tests, build the AppImage and the tarball, and publish a release with both, their checksums and the license notices:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

**Android.** Pushing an `android-v*` tag that matches `noicenoize.version` in `android/gradle.properties` runs the tests, builds a signed release APK and publishes it as its own release. It is not marked as the latest release, so the `releases/latest` links in the README keep pointing at the desktop one.

```sh
git tag android-v0.1.0 && git push origin android-v0.1.0
```

The APK has to be signed with the same key every time, or phones refuse to update the app. Make the key once and keep a copy somewhere safe; if it is lost, nobody can update without uninstalling first:

```sh
keytool -genkeypair -v -keystore noicenoize-release.jks -alias noicenoize \
  -keyalg RSA -keysize 4096 -validity 10000
base64 -w0 noicenoize-release.jks    # → the value of ANDROID_KEYSTORE_BASE64
```

Then add four secrets under the repository's *Settings → Secrets and variables → Actions*:

| | |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | The keystore file, base64-encoded |
| `ANDROID_KEYSTORE_PASSWORD` | The keystore's password |
| `ANDROID_KEY_ALIAS` | The key's alias (`noicenoize` above) |
| `ANDROID_KEY_PASSWORD` | The key's password |

To make the same signed build by hand, set `NOICENOIZE_KEYSTORE` (the path of the keystore), `NOICENOIZE_KEYSTORE_PASSWORD`, `NOICENOIZE_KEY_ALIAS` and `NOICENOIZE_KEY_PASSWORD` and run `./gradlew assembleRelease`. Without them the release APK comes out unsigned.

## License notices

`packaging/third-party-licenses.py OUT [PACKAGE]` collects the license notices of every crate in a build into one file. The release builds run it; `PACKAGE` is `noicenoize` (the default) or `noicenoize-android`.
