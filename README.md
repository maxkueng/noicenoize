# noicenoize

A colored-noise generator for Linux, with an Android version in the works. You shape the noise yourself, from white to pink to brown to the deepest red, and watch what you're hearing in real time.

![noicenoize playing the Ocean preset](docs/screenshot.png)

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

### From source

You need Rust (edition 2024) and the ALSA headers (`alsa-lib` on Arch, `libasound2-dev` on Debian/Ubuntu).

```sh
cargo install --path crates/desktop
install -Dm644 packaging/linux/noicenoize.desktop ~/.local/share/applications/noicenoize.desktop
install -Dm644 packaging/linux/noicenoize.svg ~/.local/share/icons/hicolor/scalable/apps/noicenoize.svg
```

The desktop entry runs `noicenoize`, so `~/.cargo/bin` has to be on the `PATH` your desktop session uses. Otherwise, put the full path in its `Exec=` line.

To build the AppImage yourself (needs Docker; builds inside Debian 11 so the result runs on older distros):

```sh
./packaging/linux/build-appimage.sh   # → dist/noicenoize-x86_64.AppImage
```

### Android

There is no release for Android yet. You can build a debug APK yourself, see [Android](#android-1) below. It is an early build with a layout for phones. It keeps playing in the background and with the screen off, and mixes with whatever other apps are playing. Still missing: an easy way to get at exported files.

## Usage

| | |
|---|---|
| Space | Play / stop |
| F | Hide the controls |
| `noicenoize --play` | Start playing on launch |
| `noicenoize --touch` | Preview the phone layout |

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

A Cargo workspace, with the platform-specific parts kept at the edges:

| | |
|---|---|
| `crates/dsp` | The signal chain. Plain math: no audio devices, files or interface. |
| `crates/app` | The application, shared by every platform: audio output, WAV export, presets, settings, visuals and interface. |
| `crates/desktop` | The Linux program: window, command line, where files go. |
| `crates/android` | The Android native library: the same, for Android. |
| `android/` | The Gradle project that packages `crates/android` into an APK. |
| `packaging/` | The AppImage build and the license notices. |

A platform tells the shared app what it offers through `Platform` in `crates/app/src/platform.rs`: where settings and exports go, whether there is a choice of outputs, whether it is operated by touch.

```sh
cargo test --workspace            # everything except the Android packaging
cargo run --release -- --touch    # the phone layout, in a phone-sized window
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

<img src="docs/phone-controls.png" alt="The phone layout with the controls shown" width="270"> <img src="docs/phone-visuals.png" alt="The phone layout with the controls hidden" width="270">

*The phone layout, here in the desktop preview (`noicenoize --touch`). On Android there is no output menu.*

Gradle runs `cargo ndk` itself. The first build compiles everything once per ABI and takes a while. To build for one ABI only, add `-Pnoicenoize.abis=arm64-v8a`.

The app needs Android 8.0 or newer. While sound plays, a foreground service (`PlaybackService`) keeps the app alive in the background and shows a notification with a stop button. The app never asks for audio focus, so other apps' sound and the noise play together and neither pauses the other. Settings are kept in the app's private storage, and exports go to `Android/data/com.maxkueng.noicenoize/files/exports`.

Built with [cpal](https://github.com/RustAudio/cpal) for audio and [egui](https://github.com/emilk/egui) for the interface.

To regenerate the screenshot, run `NOICENOIZE_SCREENSHOT=docs/screenshot.png noicenoize --play`. It plays for 35 seconds, saves the window and quits.

## Releases

Pushing a `v*` tag that matches the version in the root `Cargo.toml` makes GitHub Actions run the tests, build the AppImage and publish a release with the AppImage, its checksum and the license notices:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

## License

MIT, see [LICENSE](LICENSE). Every dependency is under a permissive license (MIT, Apache-2.0, BSD, Zlib, ISC, Unicode-3.0, CC0). The bundled fonts are under OFL-1.1 and the Ubuntu Font Licence. `packaging/third-party-licenses.py` collects the notices of everything in the Linux build into `THIRD-PARTY-LICENSES.txt`, which is shipped inside the AppImage and attached to each release.
