# NoiceNoize

A colored-noise generator for Linux and Android. You shape the noise yourself, from white to pink to brown to the deepest red, and watch what you're hearing in real time.

![NoiceNoize playing the Ocean preset](docs/screenshot.png)

## Features

- **Any noise color.** One slider covers the whole range: violet, blue, white, pink, brown/red and black. It sets how steeply the noise loses energy toward the high frequencies, from +6 to −12 dB per octave.
- **Shaping.** High-pass and low-pass filters, from gentle to very steep (6 to 48 dB/octave). Low shelf, mid peak and high shelf EQ.
- **Motion.** Slow ocean-like swells, a low-pass cutoff that slowly wanders, and crackle: sparse clicks for a fire or vinyl sound, dense ones for rain.
- **Stereo width.** From mono to fully independent noise in each ear.
- **Same loudness for every color.** Switching from white to black noise won't blow your ears out.
- **Presets.** 14 built in, and you can save your own. *Deep Red (YT 6h)* was fitted to the measured spectrum of a popular 6-hour "Super Deep Red Noise" video. It matches within 0.7 dB from 5 Hz to 3 kHz.
- **Visuals.**
  - Live spectrum, drawn over the shape your settings are designed to produce.
  - A 30-second waterfall of the spectrum.
  - A stereo-field cloud, plus level and correlation meters.
  - Colors follow the noise color, or choose one of 9 palettes or your own colors.
- **Sleep timer** that fades out over the last minute.
- **WAV export.** 16-bit (dithered), 24-bit or 32-bit float, at 44.1 to 96 kHz, up to 12 hours. Optional seamless loop with crossfaded ends.
- **Output picker** that lists your real devices (headphones, speakers, HDMI) by name.

## Install

### AppImage

Download `noicenoize-x86_64.AppImage` from the [latest release](https://github.com/maxkueng/noicenoize/releases/latest), then:

```sh
chmod +x noicenoize-x86_64.AppImage
./noicenoize-x86_64.AppImage
```

Each release also has a `.sha256` file for checking the download. It runs on x86_64 distros with glibc 2.30 or newer: Ubuntu 20.04+, Debian 11+, Fedora 32+. If it doesn't start, install `libfuse2`, or run it with `--appimage-extract-and-run`.

### Tarball

The same release has `noicenoize-x86_64-linux.tar.gz`: the plain program with its desktop entry and icon, laid out to unpack into a prefix. It is the same build as the AppImage, without the bundled libraries, so it needs the usual desktop ones from your system (ALSA, and X11 or Wayland with OpenGL or Vulkan).

```sh
tar -xzf noicenoize-x86_64-linux.tar.gz -C ~/.local    # → ~/.local/bin/noicenoize
```

### From source

You need Rust (edition 2024) and the ALSA headers (`alsa-lib` on Arch, `libasound2-dev` on Debian/Ubuntu).

```sh
cargo install --git https://github.com/maxkueng/noicenoize noicenoize
```

That builds the latest code and puts `noicenoize` in `~/.cargo/bin`. From a checkout, the same with the desktop entry and icon:

```sh
cargo install --path crates/desktop
install -Dm644 packaging/linux/noicenoize.desktop ~/.local/share/applications/noicenoize.desktop
install -Dm644 packaging/linux/noicenoize.svg ~/.local/share/icons/hicolor/scalable/apps/noicenoize.svg
```

The desktop entry runs `noicenoize`, so `~/.cargo/bin` has to be on the `PATH` your desktop session uses. Otherwise, put the full path in its `Exec=` line.

To build the AppImage and the tarball yourself (needs Docker; builds inside Debian 11 so the result runs on older distros):

```sh
./packaging/linux/build.sh   # → dist/noicenoize-x86_64.AppImage, dist/noicenoize-x86_64-linux.tar.gz
```

### Android

Download `noicenoize-android-<version>.apk` from the newest *NoiceNoize for Android* entry on the [releases page](https://github.com/maxkueng/noicenoize/releases) and open it on the phone; Android asks once whether your browser may install apps. It needs Android 8.0 or newer. To build it yourself, see [Android](#android-1) below. It is an early version with its own, native interface. It keeps playing in the background and with the screen off, and mixes with whatever other apps are playing. Not there yet on Android: the color options for the visuals and WAV export.

## Usage

| | |
|---|---|
| Space | Play / stop |
| F | Hide the controls |
| `noicenoize --play` | Start playing on launch |

Settings and your own presets are saved in `~/.config/noicenoize/state.json`. Exports go to `~/Music/noicenoize/`.

## How it works

The signal chain, in order:

1. **White noise:** a separate generator for each ear.
2. **Color tilt:** a 1/f^α curve, built from pole/zero pairs every half octave.
3. **Filters:** Butterworth high-pass and low-pass.
4. **EQ:** low shelf, mid peak and high shelf.
5. **Loudness normalisation.**
6. **Stereo width.**
7. **Crackle.**
8. **Swells and cutoff drift.**
9. **Volume.**
10. **Soft clipper.**

Everything runs in f64. The normalisation gain comes from integrating the chain's frequency response, so every color hits the same RMS level without any runtime level tracking. Tests check the color slopes against theory and the measured loudness against the target.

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

An interface drives a `Session` (`crates/core/src/session.rs`): it edits the session's settings, and the session sees to the sound, the presets and saving. On Android the Kotlin side does this through JSON requests (`crates/android/src/bridge.rs`), each answered with the state to show.

```sh
cargo test --workspace                        # all the Rust, including the Android bridge
(cd android && ./gradlew testDebugUnitTest)   # the Kotlin side, without a phone
```

## Android

You need the Rust targets, [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), a JDK (17 or 21; Gradle 8 does not run on newer ones) and the Android SDK with the NDK version named in `android/gradle/libs.versions.toml`:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
sdkmanager "ndk;28.2.13676358"    # ANDROID_HOME must point at the SDK

cd android
./gradlew assembleDebug           # → app/build/outputs/apk/debug/app-debug.apk
./gradlew installDebug            # or straight onto a connected device
```

<img src="docs/android-dark.png" alt="The Android app in dark mode" width="270"> <img src="docs/android-light.png" alt="The Android app in light mode" width="270">

<img src="docs/android-waterfall.png" alt="The waterfall on Android" width="270"> <img src="docs/android-stereo.png" alt="The stereo field on Android" width="270">

*The Android app, dark and light, and the other two visuals: swipe the spectrum sideways to get to them. On Android 12 and newer it takes its colors from your wallpaper. These pictures are drawn by `ScreenshotTest` with a made-up spectrum: `./gradlew testDebugUnitTest` puts them in `app/build/screenshots`.*

Gradle runs `cargo ndk` itself. The first build compiles everything once per ABI and takes a while. To build for one ABI only, add `-Pnoicenoize.abis=arm64-v8a`.

The app needs Android 8.0 or newer. While sound plays, a foreground service (`PlaybackService`) keeps the app alive in the background and shows a notification with a stop button. The app never asks for audio focus, so other apps' sound and the noise play together and neither pauses the other. If the other app is too loud next to the noise, turn on *Quieten other apps* in the menu: the app then asks Android to turn the others down while it plays, as it does for a navigation voice. How much is up to Android, and an app that starts playing afterwards gets its full volume back, so start the noise last. The sound belongs to the app's process, not to its screen, so closing the app from the recent apps doesn't stop it: the notification does. Unplugging headphones stops it too. Settings are kept in the app's private storage.

Built with [cpal](https://github.com/RustAudio/cpal) for audio, [egui](https://github.com/emilk/egui) for the desktop interface and [Jetpack Compose](https://developer.android.com/compose) for the Android one.

To regenerate the desktop screenshot, run `NOICENOIZE_SCREENSHOT=docs/screenshot.png noicenoize --play`. It plays for 35 seconds, saves the window and quits.

## Releases

The desktop program and the Android app are versioned and released separately.

**Linux.** Pushing a `v*` tag that matches the version in the root `Cargo.toml` makes GitHub Actions run the tests, build the AppImage and the tarball, and publish a release with both, their checksums and the license notices:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

**Android.** Pushing an `android-v*` tag that matches `noicenoize.version` in `android/gradle.properties` runs the tests, builds a signed release APK and publishes it as its own release. It is not marked as the latest release, so the `releases/latest` link above keeps pointing at the desktop one.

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

## License

MIT, see [LICENSE](LICENSE). Every dependency is under a permissive license (MIT, Apache-2.0, BSD, Zlib, ISC, Unicode-3.0, CC0). The bundled fonts are under OFL-1.1 and the Ubuntu Font Licence. `packaging/third-party-licenses.py` collects the notices of everything in a build into `THIRD-PARTY-LICENSES.txt`, which is shipped inside the AppImage and the tarball and attached to each release.
