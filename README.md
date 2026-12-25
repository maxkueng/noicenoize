# NoiceNoize

A colored-noise generator for Linux and Android. You shape the noise yourself, from white to pink to brown to the deepest red, and watch what you're hearing in real time.

![NoiceNoize playing the Ocean preset](docs/screenshot.png)

To listen without installing anything, the built-in presets are on [YouTube](https://www.youtube.com/@noicenoize) as long, seamless videos.

- [Features](#features)
- [Install on Linux](#install-on-linux)
- [Install on Android](#install-on-android)
- [Using it](#using-it)
- [Releases](#releases)
- [How it works](#how-it-works)
- [Building from source](#building-from-source)
- [Contributing](#contributing)
- [Vibe coded](#vibe-coded)

## Features

- **Any noise color.** One slider covers the whole range: violet, blue, white, pink, brown/red and black. It sets how steeply the noise loses energy toward the high frequencies, from +6 to −12 dB per octave.
- **Shaping.** High-pass and low-pass filters, from gentle to very steep (6 to 48 dB/octave). Low shelf, mid peak and high shelf EQ.
- **Motion.** Slow ocean-like swells, a low-pass cutoff that slowly wanders, and crackle: sparse clicks for a fire or vinyl sound, dense ones for rain.
- **Stereo width.** From mono to fully independent noise in each ear.
- **Same loudness for every color.** Switching from white to black noise won't blow your ears out.
- **Presets.** 14 built in, and you can save your own. *Deep Red (YT 6h)* was fitted to the measured spectrum of a popular 6-hour "Super Deep Red Noise" video. It matches within 0.7 dB from 5 Hz to 3 kHz.
- **Visuals.**
  - Live spectrum, drawn over the shape your settings are designed to produce.
  - A 30-second waterfall of the spectrum, or the last seconds as a landscape of lines that comes toward you. The two panels beside the stereo field each show whichever of the three you choose.
  - A stereo-field cloud, plus level and correlation meters.
  - Colors follow the noise color, or choose one of 9 palettes or your own colors.
- **Sleep timer** that fades out over the last minute.
- **WAV export.** 16-bit (dithered), 24-bit or 32-bit float, at 44.1 to 96 kHz, up to 12 hours. Optional seamless loop with crossfaded ends.
- **Video export.** A video of a sound with its visuals, hours long, made in minutes: for YouTube and the like.
- **Output picker** that lists your real devices (headphones, speakers, HDMI) by name.

The Android app has the same sound, controls, presets, visuals and sleep timer. It doesn't have the color options for the visuals or the WAV and video export yet.

## Install on Linux

There are three ways. If you're not sure, take the AppImage.

| | | |
|---|---|---|
| [AppImage](#appimage) | One file. Download it and run it. | x86_64 |
| [Tarball](#tarball) | The plain program, unpacked into `~/.local`. Adds NoiceNoize to your app menu. | x86_64 |
| [Cargo](#cargo) | Built from source on your machine. | Any architecture Rust supports |

### AppImage

Download `noicenoize-x86_64.AppImage` from the [latest release](https://github.com/maxkueng/noicenoize/releases/latest), then:

```sh
chmod +x noicenoize-x86_64.AppImage
./noicenoize-x86_64.AppImage
```

It runs on x86_64 distros with glibc 2.30 or newer: Ubuntu 20.04+, Debian 11+, Fedora 32+. If it doesn't start, install `libfuse2`, or run it with `--appimage-extract-and-run`.

To update, download the newer file. To remove it, delete the file.

### Tarball

Download `noicenoize-x86_64-linux.tar.gz` from the [latest release](https://github.com/maxkueng/noicenoize/releases/latest) and unpack it into `~/.local`:

```sh
tar -xzf noicenoize-x86_64-linux.tar.gz -C ~/.local
```

That puts the program at `~/.local/bin/noicenoize` and adds a NoiceNoize entry with its icon to your app menu. If the menu entry does nothing, `~/.local/bin` is not on your `PATH`: add it, or put the full path in the `Exec=` line of `~/.local/share/applications/noicenoize.desktop`.

It is the same build as the AppImage and runs on the same distros, but uses your system's libraries: ALSA, and X11 or Wayland with OpenGL or Vulkan. A desktop install has all of these.

To update, unpack the newer tarball the same way. To remove it:

```sh
rm ~/.local/bin/noicenoize ~/.local/share/applications/noicenoize.desktop \
   ~/.local/share/icons/hicolor/scalable/apps/noicenoize.svg
rm -r ~/.local/share/doc/noicenoize
```

### Cargo

You need a current [Rust](https://rustup.rs), a C compiler and the ALSA headers:

| | |
|---|---|
| Debian, Ubuntu | `sudo apt install build-essential pkg-config libasound2-dev` |
| Fedora | `sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel` |
| Arch | `sudo pacman -S base-devel alsa-lib` |

Then:

```sh
cargo install --locked --git https://github.com/maxkueng/noicenoize noicenoize
```

This builds the newest code and installs it as `~/.cargo/bin/noicenoize`. Start it with `noicenoize`. To build a released version instead, name its tag: add `--tag v0.1.0`.

For an app menu entry, add the desktop file and icon:

```sh
base=https://raw.githubusercontent.com/maxkueng/noicenoize/master/packaging/linux
curl -fL --create-dirs -o ~/.local/share/applications/noicenoize.desktop $base/noicenoize.desktop
curl -fL --create-dirs -o ~/.local/share/icons/hicolor/scalable/apps/noicenoize.svg $base/noicenoize.svg
```

The entry runs `noicenoize`, so `~/.cargo/bin` has to be on the `PATH` your desktop session uses. Otherwise, put the full path in its `Exec=` line.

To update, run the `cargo install` command again. To remove it, run `cargo uninstall noicenoize`.

## Install on Android

<img src="docs/android-dark.png" alt="The Android app in dark mode" width="270"> <img src="docs/android-light.png" alt="The Android app in light mode" width="270">

You need Android 8.0 or newer. The app is not in an app store; you install the APK yourself:

1. On the phone, open the [releases page](https://github.com/maxkueng/noicenoize/releases) and find the newest *NoiceNoize for Android* entry.
2. Download `noicenoize-android-<version>.apk` and open it.
3. The first time, Android asks whether your browser may install apps. Allow it, then confirm the install.

To update, install the newer APK the same way; your presets and settings stay. Or from a computer: `adb install -r noicenoize-android-<version>.apk`.

For automatic updates, you can use [Obtainium](https://github.com/ImranR98/Obtainium), an app that installs and updates apps straight from their releases. Add `https://github.com/maxkueng/noicenoize` as an app in it. The Linux releases are in the same list, so if it finds no APK, set its release title filter to `Android`.

On Android 13 and newer the app asks for one permission: showing notifications. It uses it for the notification with the stop button while sound plays. The app has no internet access.

## Using it

Press play, pick a preset, then change whatever you like. Every change is heard at once and saved, so the app opens the way you left it. To keep a sound, save it as a preset of your own.

### On Linux

| | |
|---|---|
| Space | Play / stop |
| F | Hide the controls |
| `noicenoize --play` | Start playing on launch |

Settings and your own presets are saved in `~/.config/noicenoize/state.json`. Exports go to `~/Music/noicenoize/`.

A WAV exported as a seamless loop repeats without a seam, swells and drift included: they are laid out so that the end runs into the start.

### Making a video

`noicenoize export-video` makes a video of a sound with its visuals, without recording anything. It needs [ffmpeg](https://ffmpeg.org) installed.

```sh
noicenoize export-video --preset Ocean --hours 10
```

That writes `ocean-10h.mp4` into the folder you are in: ten hours at 1080p, with the preset's name and settings in the picture.

![A frame of the Ocean video](docs/video-ocean.png)

It does not draw ten hours. It makes one seamless loop of the sound, 20 minutes unless you say otherwise, draws the visuals from it, and repeats that to the length you asked for. Sound and picture both run through the repeat without a seam.

| | |
|---|---|
| `--preset NAME` | The sound: a built-in preset or one of yours. Without it, what the app is set to now. |
| `--hours N` | Length of the video. Default 10. YouTube takes up to 12. Several, like `--hours 1,2,5,10`, make a video of each length from the same loop, which takes little longer than making one. |
| `--loop-minutes N` | Length of the part that repeats. Default 20. |
| `--fps N` | 24, 25, 30, 50 or 60. Default 30. |
| `--height N` | Picture height: 1080 (default), 1440, 2160 … |
| `--fade-in N` | The sound fades in over the first N seconds, so that it does not start at full volume. Default 5; 0 for none. |
| `--fade-out N` | The sound fades out over the last N seconds, so that it does not stop at once. Default 60; 0 for none. |
| `--lossless` | Keep the sound exactly as it was made (FLAC) instead of compressing it (AAC). Joining is several times faster and the file a little bigger; not every player plays such a file. |
| `-o FILE.mp4`, `--out FILE.mp4` | Where to write it. Default: the current folder, named after the preset and length. With several lengths, each gets its length in the name. |
| `--thumbnail-only` | Make only the picture that goes with the video. |

A picture to go with the video, `ocean-10h.png`, is written next to it. The sound is as loud as it can be without clipping, whatever volume the app is set to. The colors are the ones chosen under *Visuals* in the app. Expect roughly 25 MB per minute of video at 1080p, so about 15 GB for ten hours; the loop takes a few minutes to draw with a graphics card and much longer without one.

For one picture of several presets, for example for a playlist of their videos, there is `noicenoize export-cover`. It draws them one behind the other as a landscape of lines, by default the plain colors from violet to black. `noicenoize export-cover --hours 1,2,5,10` writes `colored-noise-1h.png` to `colored-noise-10h.png`, each with its length under the title; `--presets A,B,C` picks the presets, `--title` the words and `-o` the file.

A known imperfection: where the loop repeats, the stereo view of sounds close to plain white noise goes soft at its edge for about three seconds. The sound is as loud there as anywhere else.

### On Android

<img src="docs/android-waterfall.png" alt="The waterfall on Android" width="270"> <img src="docs/android-stereo.png" alt="The stereo field on Android" width="270">

- **Visuals.** Swipe the spectrum sideways for the waterfall and the stereo field.
- **Sleep timer.** The moon at the top.
- **In the background.** The noise keeps playing with the screen off and while you use other apps. A notification with a stop button is shown for as long as it plays. Closing the app from the recent apps doesn't stop the sound: the notification, or the stop button in the app, does. Unplugging your headphones stops it too.
- **With other apps.** The noise mixes with whatever else is playing, such as music or a video, and neither pauses the other.
- **Quieten other apps**, in the menu. If the other app is too loud next to the noise, turn this on: Android then turns the others down while the noise plays, as it does for a navigation voice. How much is up to Android. An app that starts playing afterwards gets its full volume back, so start the noise last.
- **Colors.** On Android 12 and newer the app takes its colors from your wallpaper.

## Releases

The Linux program and the Android app have their own version numbers and their own releases, all on the [releases page](https://github.com/maxkueng/noicenoize/releases). The tag tells you which is which:

| Tag | Release | Files |
|---|---|---|
| `v1.2.3` | NoiceNoize for Linux, version 1.2.3 | `noicenoize-x86_64.AppImage`, `noicenoize-x86_64-linux.tar.gz` |
| `android-v1.2.3` | NoiceNoize for Android, version 1.2.3 | `noicenoize-android-1.2.3.apk` |

The two numbers move separately, so Linux 1.2.3 and Android 1.2.3 are not the same state of the code. The [latest release](https://github.com/maxkueng/noicenoize/releases/latest) link always goes to the newest Linux one; Android releases are listed on the releases page with *for Android* in their title.

Each tag is also the exact source that release was built from, so you can [build](#building-from-source) any release yourself.

Every file has a `.sha256` next to it for checking the download. Download both into the same folder, then:

```sh
sha256sum -c noicenoize-x86_64.AppImage.sha256
```

Android APKs are all signed with the same key. That is how your phone knows an update comes from the same place, and why it refuses an APK built by someone else as an update.

Each release also has `THIRD-PARTY-LICENSES.txt`, the license notices of everything in that build.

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

## Building from source

Get the code first:

```sh
git clone https://github.com/maxkueng/noicenoize
cd noicenoize
git checkout <tag>      # optional: a release instead of the newest code, see Releases
```

### Linux

You need a current Rust, a C compiler and the ALSA headers; [Cargo](#cargo) above lists the packages per distro.

```sh
cargo run --release -p noicenoize       # build and start it
cargo install --path crates/desktop     # or install it as ~/.cargo/bin/noicenoize
cargo test --workspace                  # check that your build is sound
```

To build the AppImage and the tarball the way the released ones are built (needs Docker; builds inside Debian 11 so the result runs on older distros):

```sh
./packaging/linux/build.sh   # → dist/noicenoize-x86_64.AppImage, dist/noicenoize-x86_64-linux.tar.gz
```

### Android

You need Rust with the Android targets, [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), a JDK (17 or 21; Gradle 8 does not run on newer ones) and the Android SDK with the NDK version named in `android/gradle/libs.versions.toml`:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
sdkmanager "ndk;28.2.13676358"    # ANDROID_HOME must point at the SDK

cd android
./gradlew assembleDebug           # → app/build/outputs/apk/debug/app-debug.apk
./gradlew installDebug            # or straight onto a connected device
```

Gradle runs `cargo ndk` itself. The first build compiles everything once per ABI and takes a while. To build for one ABI only, add `-Pnoicenoize.abis=arm64-v8a`.

An APK you build is signed with your own debug key, not the release key. Android won't install it over a released version or the other way round: uninstall the one you have first, which also removes your presets.

## Contributing

How the code is laid out, the checks a change has to pass and how releases are made are in [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT, see [LICENSE](LICENSE). Every dependency is under a permissive license (MIT, Apache-2.0, BSD, Zlib, ISC, Unicode-3.0, CC0). The bundled fonts are under OFL-1.1 and the Ubuntu Font Licence. The notices of everything in a build are in `THIRD-PARTY-LICENSES.txt`, which is shipped inside the AppImage and the tarball and attached to each release.

## Vibe coded

NoiceNoize is fully vibe coded. All of the code, the tests and this README were written by an AI coding agent ([Claude Code](https://claude.com/claude-code)); a human said what the app should do, tried it out and decided what stays. Nobody has reviewed the code line by line, so read it with that in mind before you build on it.
