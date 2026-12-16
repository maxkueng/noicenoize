# noicenoize

A colored-noise generator for Linux. You shape the noise yourself, from white to pink to brown to the deepest red, and watch what you're hearing in real time.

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

If you have `noicenoize-x86_64.AppImage` (or build one, see below):

```sh
chmod +x noicenoize-x86_64.AppImage
./noicenoize-x86_64.AppImage
```

It runs on x86_64 distros with glibc 2.30 or newer: Ubuntu 20.04+, Debian 11+, Fedora 32+. If it doesn't start, install `libfuse2`, or run it with `--appimage-extract-and-run`.

### From source

You need Rust (edition 2024) and the ALSA headers (`alsa-lib` on Arch, `libasound2-dev` on Debian/Ubuntu).

```sh
cargo install --path .
install -Dm644 noicenoize.desktop ~/.local/share/applications/noicenoize.desktop
```

`noicenoize.desktop` runs `noicenoize`, so `~/.cargo/bin` has to be on the `PATH` your desktop session uses. Otherwise, put the full path in its `Exec=` line.

To build the AppImage yourself (needs Docker; builds inside Debian 11 so the result runs on older distros):

```sh
./packaging/build-appimage.sh   # → dist/noicenoize-x86_64.AppImage
```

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

Built with [cpal](https://github.com/RustAudio/cpal) for audio and [egui](https://github.com/emilk/egui) for the interface.

To regenerate the screenshot, run `NOICENOIZE_SCREENSHOT=docs/screenshot.png noicenoize --play`. It plays for 35 seconds, saves the window and quits.
