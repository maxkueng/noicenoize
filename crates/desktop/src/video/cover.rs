//! `noicenoize export-cover`: one picture for several sounds, for example
//! for a playlist of their videos.
//!
//! The sounds lie one behind the other as lines of a landscape: each line is
//! a moment of a sound's spectrum, and from the back to the front the lines
//! pass from the first sound to the last, in shape and in color. The lines
//! between two sounds are mixtures of both. The words and the grime are the
//! thumbnail's.

use super::thumbnail::{self, H, Sizes, W};
use noicenoize_core::export;
use noicenoize_core::look::noise_tint;
use noicenoize_core::presets;
use noicenoize_core::settings::Settings;
use noicenoize_dsp::{Params, Rng};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub const USAGE: &str = "\
noicenoize export-cover [options]

Makes one picture of several sounds, for example for a playlist.

  --presets A,B,C      the sounds, from the back of the picture to the
                       front (default: the plain colors, violet to black)
  --title TEXT         the words across it (default \"Colored Noise\")
  --hours N            a length to write under the title. Several, like
                       1,2,5,10, make a picture for each
  -o, --out FILE.png   where to write it (default: here, named after the
                       title, like colored-noise.png). With lengths, each
                       gets its length in the name";

/// The built-in sounds that are a color and nothing else, brightest first.
const COLORS: [&str; 9] = [
    "Violet",
    "Blue",
    "White",
    "Grey-ish",
    "Pink",
    "Brown",
    "Deep Red",
    "Super Deep Red",
    "Black",
];

const SAMPLE_RATE: u32 = 48_000;
/// This much of each sound is measured.
const LISTEN_SECS: f64 = 40.0;
const FFT_LEN: usize = 8192;
/// Lines drawn for each sound.
const LINES_EACH: usize = 8;
/// The top this many dB of a sound are drawn; what is quieter lies flat.
const RANGE_DB: f32 = 38.0;

/// Where the farthest line lies and, below the picture's edge, the nearest.
const FAR: f32 = 312.0;
const NEAR: f32 = 730.0;
/// How far the loudest part of a line rises above where it lies.
const RISE: f32 = 88.0;

const SIZES: Sizes = Sizes {
    title: 146.0,
    line: 54.0,
    left: 82.0,
    wrap: W as f32,
};
const WORDS_TOP: f32 = 33.0;

struct Sound {
    name: String,
    params: Params,
}

/// A sound as the picture needs it.
struct Measured {
    /// The spectrum at each column, in dB under its loudest part.
    shape: Vec<f32>,
    /// How single moments differ from that, in dB.
    moments: Vec<Vec<f32>>,
    color: [f32; 3],
}

/// One line of the landscape: its height at each column (0 lies flat) and
/// its color.
struct Line {
    height: Vec<f32>,
    color: [f32; 3],
}

/// Runs the command. `args` are those after `export-cover`.
pub fn run(args: &[String], settings_file: Option<&Path>) -> Result<(), String> {
    let settings = settings_file.map(Settings::load).unwrap_or_default();
    let (mut wanted, mut title, mut hours, mut out) = (None, None, Vec::<f64>::new(), None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = |what: &str| {
            args.next()
                .ok_or_else(|| format!("{arg} needs {what} after it"))
        };
        match arg.as_str() {
            "--presets" => wanted = Some(value("presets' names")?.clone()),
            "--title" => title = Some(value("the words")?.clone()),
            "--hours" => {
                hours = value("a number")?
                    .split(',')
                    .map(|n| {
                        let n = n.trim();
                        n.parse()
                            .ok()
                            .filter(|h| *h > 0.0)
                            .ok_or_else(|| format!("--hours: {n:?} is not a length"))
                    })
                    .collect::<Result<_, _>>()?
            }
            "-o" | "--out" => out = Some(PathBuf::from(value("a file name")?)),
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            other => return Err(format!("unexpected {other:?}; the file goes after -o")),
        }
    }

    let names: Vec<String> = match &wanted {
        Some(list) => list.split(',').map(|n| n.trim().to_string()).collect(),
        None => COLORS.iter().map(|n| n.to_string()).collect(),
    };
    if names.len() < 2 {
        return Err("--presets needs at least two, with commas between them".into());
    }
    let all = presets::builtin();
    let sounds = names
        .iter()
        .map(|wanted| {
            all.iter()
                .chain(&settings.presets)
                .find(|p| p.name.eq_ignore_ascii_case(wanted))
                .map(|p| Sound {
                    name: p.name.clone(),
                    params: p.params,
                })
                .ok_or_else(|| {
                    let names: Vec<&str> = all
                        .iter()
                        .chain(&settings.presets)
                        .map(|p| p.name.as_str())
                        .collect();
                    format!(
                        "no preset named {wanted:?}. There are: {}",
                        names.join(", ")
                    )
                })
        })
        .collect::<Result<Vec<_>, _>>()?;

    let title = title.unwrap_or_else(|| "Colored Noise".into());
    let out = out.unwrap_or_else(|| PathBuf::from(format!("{}.png", export::slug(&title))));
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }

    let mut rng = Rng::new(7);
    let mut measured = Vec::new();
    for sound in &sounds {
        eprintln!("  listening to {}", sound.name);
        measured.push(measure(sound, &mut rng)?);
    }
    let landscape = landscape(&lines(&measured), &mut rng);

    // One picture without a length, or one for each length.
    let pictures: Vec<(String, PathBuf)> = if hours.is_empty() {
        vec![(String::new(), out)]
    } else {
        hours.sort_by(f64::total_cmp);
        hours.dedup();
        hours
            .iter()
            .map(|&h| {
                let stem = out.file_stem().unwrap_or_default().to_string_lossy();
                let (short, long) = length(h);
                (long, out.with_file_name(format!("{stem}-{short}.png")))
            })
            .collect()
    };
    for (line, path) in pictures {
        write(&landscape, &title, &line, &mut rng, &path)?;
        eprintln!("{}", path.display());
    }
    Ok(())
}

/// A length for a file name and for the picture: `1h` and `1 HOUR`.
fn length(hours: f64) -> (String, String) {
    let amount = |n: f64, unit: &str| {
        let n = (n * 10.0).round() / 10.0;
        format!("{n} {unit}{}", if n == 1.0 { "" } else { "S" })
    };
    if hours >= 1.0 {
        (format!("{hours}h"), amount(hours, "HOUR"))
    } else {
        let minutes = (hours * 60.0).round();
        (format!("{minutes}min"), amount(minutes, "MINUTE"))
    }
}

/// Renders the start of a sound and measures its spectrum at each column of
/// the picture (20 Hz to 20 kHz, evenly by pitch): on average, and at a few
/// moments picked at random.
fn measure(sound: &Sound, rng: &mut Rng) -> Result<Measured, String> {
    let mut mono = Vec::with_capacity((LISTEN_SECS as usize) * SAMPLE_RATE as usize);
    export::render(
        &sound.params,
        SAMPLE_RATE,
        LISTEN_SECS,
        false,
        &AtomicBool::new(false),
        |chunk, _| {
            mono.extend(chunk.as_chunks::<2>().0.iter().map(|f| (f[0] + f[1]) / 2.0));
            Ok(())
        },
    )?;

    let fft = FftPlanner::<f32>::new().plan_fft_forward(FFT_LEN);
    let window: Vec<f32> = (0..FFT_LEN)
        .map(|i| 0.5 - 0.5 * (i as f32 / (FFT_LEN - 1) as f32 * std::f32::consts::TAU).cos())
        .collect();
    let mut buffer = vec![Complex::new(0f32, 0f32); FFT_LEN];
    let mut power_at = |start: usize, into: &mut [f32]| {
        for ((b, x), w) in buffer.iter_mut().zip(&mono[start..]).zip(&window) {
            *b = Complex::new(x * w, 0.0);
        }
        fft.process(&mut buffer);
        for (p, c) in into.iter_mut().zip(&buffer) {
            *p += c.norm_sqr();
        }
    };
    // In dB at each column, between the two measurements nearest its pitch,
    // then smoothed a little along the columns.
    let bin_hz = SAMPLE_RATE as f32 / FFT_LEN as f32;
    let columns = |power: &[f32]| -> Vec<f32> {
        let db: Vec<f32> = (0..W)
            .map(|c| {
                let at = 20.0 * 1000f32.powf((c as f32 + 0.5) / W as f32) / bin_hz;
                let i = (at as usize).min(power.len() - 2);
                let t = at - i as f32;
                10.0 * (power[i] * (1.0 - t) + power[i + 1] * t).max(1e-30).log10()
            })
            .collect();
        (0..W)
            .map(|c| {
                let (mut sum, mut weights) = (0.0, 0.0);
                for k in 0..13 {
                    let weight = 0.5 - 0.5 * (k as f32 / 12.0 * std::f32::consts::TAU).cos();
                    sum += db[(c + k).saturating_sub(6).min(W - 1)] * weight;
                    weights += weight;
                }
                sum / weights
            })
            .collect()
    };

    let mut total = vec![0f32; FFT_LEN / 2 + 1];
    for start in (0..=mono.len() - FFT_LEN).step_by(FFT_LEN) {
        power_at(start, &mut total);
    }
    let average = columns(&total);
    let loudest = average.iter().fold(f32::MIN, |a, &b| a.max(b));

    // Three overlapping stretches make a moment: ragged, but not wild.
    let count = ((mono.len() - FFT_LEN) / FFT_LEN + 1) as f32;
    let moments = (0..LINES_EACH)
        .map(|_| {
            let start = (rng.unit() * (mono.len() - 2 * FFT_LEN) as f64) as usize;
            let mut power = vec![0f32; FFT_LEN / 2 + 1];
            for step in 0..3 {
                power_at(start + step * FFT_LEN / 2, &mut power);
            }
            // On the scale of the average, which is the sum of `count`.
            power.iter_mut().for_each(|p| *p *= count / 3.0);
            columns(&power)
                .iter()
                .zip(&average)
                .map(|(m, a)| m - a)
                .collect()
        })
        .collect();

    let tint = noise_tint(sound.params.color).map(|c| c as f32 / 255.0);
    Ok(Measured {
        shape: average.iter().map(|db| db - loudest).collect(),
        moments,
        color: tint,
    })
}

/// The lines of the landscape, from the back to the front: from the first
/// sound to the last, each line a step further along in shape and in color,
/// with the raggedness of a moment of the sound it is nearest to.
fn lines(sounds: &[Measured]) -> Vec<Line> {
    let total = sounds.len() * LINES_EACH;
    (0..total)
        .map(|n| {
            let along = n as f32 / (total - 1) as f32 * (sounds.len() - 1) as f32;
            let from = (along as usize).min(sounds.len() - 2);
            let t = along - from as f32;
            let (a, b) = (&sounds[from], &sounds[from + 1]);
            let moment = &if t < 0.5 { a } else { b }.moments[n % LINES_EACH];
            let height = (0..W)
                .map(|c| {
                    let db = a.shape[c] * (1.0 - t) + b.shape[c] * t + moment[c];
                    ((db + RANGE_DB) / RANGE_DB).clamp(0.0, 1.15).powf(1.6)
                })
                .collect();
            let color = [0, 1, 2].map(|c| a.color[c] * (1.0 - t) + b.color[c] * t);
            Line { height, color }
        })
        .collect()
}

/// Draws the lines, each hiding what lies behind it, the far ones dimmer,
/// then the glow, the scan lines, the grain and the dark corners. Returns
/// red, green and blue for each pixel.
fn landscape(lines: &[Line], rng: &mut Rng) -> [Vec<f32>; 3] {
    let mut picture = [(); 3].map(|_| vec![0f32; W * H]);
    for (n, line) in lines.iter().enumerate() {
        let near = n as f32 / (lines.len() - 1) as f32;
        let lies = FAR + (NEAR - FAR) * near;
        let brightest = line.color.iter().fold(0.01f32, |a, &b| a.max(b));
        let light = 0.30 + 0.70 * near.powf(1.2);
        let color = line.color.map(|c| (c / brightest).powf(1.35) * light);
        let row = |c: usize| lies - line.height[c.min(W - 1)] * RISE;
        for x in 0..W {
            let (a, b) = (row(x), row(x + 1));
            let (high, low) = (a.min(b), a.max(b));
            // Nothing behind shows below the line.
            let from = (high.floor().max(0.0) as usize).min(H);
            for channel in &mut picture {
                for y in from..H {
                    channel[y * W + x] = 0.0;
                }
            }
            // The line, two pixels thick.
            let first = ((high - 2.0).floor().max(0.0) as usize).min(H);
            let last = ((low + 2.0).ceil().max(0.0) as usize).min(H);
            for y in first..last {
                let covered =
                    ((y as f32 + 1.0).min(low + 1.0) - (y as f32).max(high - 1.0)).clamp(0.0, 1.0);
                for (channel, c) in picture.iter_mut().zip(color) {
                    let pixel = &mut channel[y * W + x];
                    *pixel = pixel.max(covered * c);
                }
            }
        }
    }

    for (channel, floor) in picture.iter_mut().zip([0.03, 0.025, 0.035]) {
        let glowing = thumbnail::bloom(channel, &[(5, 1.1 / 1.25), (21, 0.8 / 1.25)]);
        for (i, (pixel, lit)) in channel.iter_mut().zip(glowing).enumerate() {
            let (x, y) = ((i % W) as f32, (i / W) as f32);
            let scan = if (i / W).is_multiple_of(3) { 0.6 } else { 1.0 };
            let grain = 0.016 * thumbnail::gaussian(rng);
            let (dx, dy) = (x / (W as f32 / 2.0) - 1.0, y / (H as f32 / 2.0) - 1.0);
            let vignette = 1.0 - 0.45 * (dx * dx + dy * dy) / 2.0;
            let v = ((lit * 1.25).min(1.0) * scan + grain) * vignette + floor;
            *pixel = v.clamp(0.0, 1.0);
        }
    }
    picture
}

/// Puts the words on the landscape and writes the picture as a PNG.
fn write(
    landscape: &[Vec<f32>; 3],
    title: &str,
    line: &str,
    rng: &mut Rng,
    path: &Path,
) -> Result<(), String> {
    let (title, line) = thumbnail::letters(title, line, &SIZES, |_, _| WORDS_TOP)?;
    let (text, stays) = thumbnail::lit(&title, &line, SIZES.title, rng);
    // The words are close to white, with a breath of warmth.
    let hue = [1.0, 0.93, 0.93];
    let mut image = image::RgbImage::new(W as u32, H as u32);
    for (i, pixel) in image.pixels_mut().enumerate() {
        let words = thumbnail::exposed(text[i], 1.0 + 0.16 * thumbnail::gaussian(rng));
        for c in 0..3 {
            let behind = landscape[c][i] * stays[i];
            let v = 1.0 - (1.0 - behind) * (1.0 - words * (0.82 + 0.18 * hue[c]));
            pixel.0[c] = (v.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    image
        .save(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(level: f32, color: [f32; 3]) -> Measured {
        Measured {
            shape: vec![level; W],
            moments: vec![vec![0.0; W]; LINES_EACH],
            color,
        }
    }

    #[test]
    fn the_lines_pass_from_the_first_sound_to_the_last() {
        let lines = lines(&[
            sound(0.0, [1.0, 0.0, 0.0]),
            sound(-RANGE_DB, [0.0, 0.0, 1.0]),
        ]);
        assert_eq!(lines.len(), 2 * LINES_EACH);
        let (back, front) = (&lines[0], &lines[lines.len() - 1]);
        assert_eq!(back.color, [1.0, 0.0, 0.0]);
        assert_eq!(front.color, [0.0, 0.0, 1.0]);
        assert!((back.height[0] - 1.0).abs() < 1e-6);
        assert_eq!(front.height[0], 0.0);
        // Each line lies lower than the one behind it.
        assert!(lines.windows(2).all(|w| w[1].height[0] < w[0].height[0]));
    }

    #[test]
    fn a_line_hides_what_is_behind_and_below_it() {
        let flat = |height: f32, color| Line {
            height: vec![height; W],
            color,
        };
        // Where a line of this height lies in the picture: the far one is
        // red, the near one green and well above the bottom edge.
        let far_row = |height: f32| (FAR - height * RISE) as usize;
        let near = flat((NEAR - 400.0) / RISE, [0.0, 1.0, 0.0]);
        let red_in = |far: f32| {
            let picture = landscape(
                &[flat(far, [1.0, 0.0, 0.0]), flat(near.height[0], near.color)],
                &mut Rng::new(1),
            );
            let row = far_row(far);
            picture[0][row * W..(row + 1) * W].iter().sum::<f32>() / W as f32
        };
        assert!(far_row(1.0) < 400 && far_row(-2.0) > 400);
        assert!(red_in(1.0) > 0.2, "above the near line it shows");
        assert!(red_in(-2.0) < 0.1, "below the near line it is hidden");
    }

    #[test]
    fn lengths_read_as_on_the_thumbnails() {
        assert_eq!(length(1.0), ("1h".into(), "1 HOUR".into()));
        assert_eq!(length(10.0), ("10h".into(), "10 HOURS".into()));
        assert_eq!(length(0.5), ("30min".into(), "30 MINUTES".into()));
    }
}
