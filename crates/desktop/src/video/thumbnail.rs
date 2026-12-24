//! The thumbnail that goes with a video: the sound's spectrum as an old
//! instrument might show it, with the preset's name across it.
//!
//! Nothing in it is made up. The curve is measured from the sound the video
//! plays, the haze around it is single moments of that sound, and the color
//! is the one the visuals use. The grime is added: hairlines, scan lines,
//! bloom and grain.

use super::offscreen::Offscreen;
use eframe::egui::{self, Color32, FontId, pos2, text::LayoutJob};
use noicenoize_dsp::Rng;
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// What YouTube asks for.
pub(super) const W: usize = 1280;
pub(super) const H: usize = 720;
/// The plot fills the picture: one column of it for each of the picture's.
const COLUMNS: usize = W;

/// This much of the sound is measured.
const LISTEN_SECS: usize = 40;
const FFT_LEN: usize = 16384;
/// Moments of the sound drawn as dots around the curve.
const MOMENTS: usize = 140;
/// The curve is the first few moments more than the average: still jagged.
const CURVE_MOMENTS: usize = 6;

const TITLE_SIZE: f32 = 172.0;
const LINE_SIZE: f32 = 38.0;
/// Where the words start, from the left edge.
const WORDS_LEFT: f32 = 82.0;
/// The title wraps past this width.
const WORDS_WIDTH: f32 = 860.0;
/// Clear of the progress bar and the length YouTube shows at the bottom.
const WORDS_BOTTOM: f32 = H as f32 - 92.0;
const WORDS_TOP: f32 = 58.0;

/// Writes the thumbnail for the sound in `sound` (raw 32-bit float stereo at
/// `sample_rate`) as a PNG. `title` is drawn large, `line` small under it.
pub fn write(
    sound: &Path,
    sample_rate: u32,
    tint: Color32,
    title: &str,
    line: &str,
    path: &Path,
) -> Result<(), String> {
    let spectra = Spectra::measure(&listen(sound, sample_rate)?, sample_rate);
    let mut rng = Rng::new(7);
    let (mut glow, curve) = trace(&spectra, &mut rng);
    let (title, line) = words(title, line, &curve)?;

    let (text, shade) = lit(&title, &line, TITLE_SIZE, &mut rng);
    for (g, s) in glow.iter_mut().zip(&shade) {
        *g *= s;
    }
    scan_lines(&mut glow);
    let glow = bloom(&glow, &[(3, 0.55), (18, 0.5), (60, 0.25)]);

    let tint = [tint.r(), tint.g(), tint.b()].map(|c| c as f32 / 255.0);
    let brightest = tint.iter().fold(0.01f32, |a, &b| a.max(b));
    let hue = tint.map(|c| c / brightest);
    let mut image = image::RgbImage::new(W as u32, H as u32);
    for (i, pixel) in image.pixels_mut().enumerate() {
        let (x, y) = ((i % W) as f32, (i / W) as f32);
        let grain = 1.0 + 0.16 * gaussian(&mut rng);
        let floor = 0.012 * rng.unit() as f32;
        let (dx, dy) = (x / (W as f32 / 2.0) - 1.0, y / (H as f32 / 2.0) - 1.0);
        let vignette = 1.0 - 0.35 * (dx * dx + dy * dy) / 2.0;
        let trace = (glow[i] * grain + floor).max(0.0) * 1.5 * vignette;
        let words = exposed(text[i], grain);
        for c in 0..3 {
            // Like phosphor: what is bright turns pale.
            let lit = 1.0 - (-trace * hue[c].powf(1.6)).exp();
            // The words are nearly white, with a breath of the color.
            let word = words * (0.82 + 0.18 * hue[c]);
            let v = 1.0 - (1.0 - lit) * (1.0 - word);
            pixel.0[c] = (v.clamp(0.0, 1.0).powf(0.9) * 255.0) as u8;
        }
    }
    image
        .save(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The start of the sound, as one channel.
fn listen(sound: &Path, sample_rate: u32) -> Result<Vec<f32>, String> {
    let io = |e: std::io::Error| format!("{}: {e}", sound.display());
    let mut bytes = Vec::new();
    File::open(sound)
        .map_err(io)?
        .take((LISTEN_SECS * sample_rate as usize * 8) as u64)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    let mono: Vec<f32> = bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|f| {
            let left = f32::from_le_bytes([f[0], f[1], f[2], f[3]]);
            let right = f32::from_le_bytes([f[4], f[5], f[6], f[7]]);
            (left + right) / 2.0
        })
        .collect();
    if mono.len() < FFT_LEN {
        return Err("the sound is too short to draw a thumbnail from".into());
    }
    Ok(mono)
}

/// The sound's spectrum at each column of the plot (20 Hz to 20 kHz, evenly
/// by pitch), in dB: moment by moment, and on average.
struct Spectra {
    moments: Vec<Vec<f32>>,
    average: Vec<f32>,
    /// The average of the first few moments.
    start: Vec<f32>,
}

impl Spectra {
    fn measure(mono: &[f32], sample_rate: u32) -> Self {
        let fft = FftPlanner::<f32>::new().plan_fft_forward(FFT_LEN);
        let window: Vec<f32> = (0..FFT_LEN)
            .map(|i| {
                let phase = i as f32 / (FFT_LEN - 1) as f32 * std::f32::consts::TAU;
                0.5 - 0.5 * phase.cos()
            })
            .collect();
        let bin_hz = sample_rate as f64 / FFT_LEN as f64;
        let hz = |column: f64| 20.0 * 1000f64.powf(column / (COLUMNS - 1) as f64);
        // Each column takes the bins between its neighbors.
        let spans: Vec<(f64, usize, usize)> = (0..COLUMNS)
            .map(|c| {
                let (low, high) = (hz(c as f64 - 0.5), hz(c as f64 + 0.5));
                let first = (low / bin_hz).ceil() as usize;
                let last = ((high / bin_hz).ceil() as usize).max(first + 1);
                (hz(c as f64) / bin_hz, first, last.min(FFT_LEN / 2))
            })
            .collect();
        let columns = |power: &[f32]| -> Vec<f32> {
            spans
                .iter()
                .map(|&(at, first, last)| {
                    if last - first <= 2 {
                        // Between two measurements: the slope, not a step.
                        let i = (at.floor() as usize).min(power.len() - 2);
                        let t = (at - i as f64) as f32;
                        power[i] * (1.0 - t) + power[i + 1] * t
                    } else {
                        power[first..last].iter().sum::<f32>() / (last - first) as f32
                    }
                })
                .collect()
        };
        let db = |power: Vec<f32>| -> Vec<f32> {
            power.iter().map(|p| 10.0 * p.max(1e-30).log10()).collect()
        };

        let mut moments = Vec::new();
        let mut total = vec![0f32; COLUMNS];
        let mut start = vec![0f32; COLUMNS];
        let mut buffer = vec![Complex::new(0f32, 0f32); FFT_LEN];
        for chunk in mono.windows(FFT_LEN).step_by(FFT_LEN / 4) {
            for ((b, x), w) in buffer.iter_mut().zip(chunk).zip(&window) {
                *b = Complex::new(x * w, 0.0);
            }
            fft.process(&mut buffer);
            let power: Vec<f32> = buffer[..=FFT_LEN / 2]
                .iter()
                .map(|c| c.norm_sqr())
                .collect();
            let power = columns(&power);
            for (t, p) in total.iter_mut().zip(&power) {
                *t += p;
            }
            if moments.len() < CURVE_MOMENTS {
                for (s, p) in start.iter_mut().zip(&power) {
                    *s += p;
                }
            }
            moments.push(db(power));
        }
        let count = moments.len() as f32;
        let first = moments.len().min(CURVE_MOMENTS) as f32;
        Self {
            average: db(total.iter().map(|t| t / count).collect()),
            start: db(start.iter().map(|s| s / first).collect()),
            moments,
        }
    }
}

/// Draws the spectrum into a picture of brightness. Also returns where the
/// curve runs: its row at each column of the plot.
fn trace(spectra: &Spectra, rng: &mut Rng) -> (Vec<f32>, Vec<f32>) {
    // The scale: a little room above the loudest part, and down to where
    // the spectrum ends, within reason.
    let smooth: Vec<f32> = (0..COLUMNS)
        .map(|c| {
            let around = &spectra.average[c.saturating_sub(4)..(c + 5).min(COLUMNS)];
            around.iter().sum::<f32>() / around.len() as f32
        })
        .collect();
    let top = smooth.iter().fold(f32::MIN, |a, &b| a.max(b)) + 9.0;
    let end = smooth[COLUMNS * 93 / 100];
    let bottom = (end.min(top - 55.0) - 4.0).max(top - 118.0);
    let height = (H - 1) as f32;
    let row = |db: f32| ((top - db) / (top - bottom) * height).clamp(0.0, height);

    let mut glow = vec![0f32; W * H];
    // A faint grid, as a measuring instrument has.
    for hz in [
        50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0f32,
    ] {
        let x = ((hz / 20.0).ln() / 1000f32.ln() * (COLUMNS - 1) as f32) as usize;
        for y in 0..H {
            glow[y * W + x] += 0.035;
        }
    }
    let mut level = (bottom / 20.0).ceil() * 20.0;
    while level < top {
        let y = row(level) as usize;
        for x in 0..W {
            glow[y * W + x] += 0.035;
        }
        level += 20.0;
    }

    // Single moments, as a haze of dots.
    let shown = spectra.moments.len().min(MOMENTS);
    for n in 0..shown {
        let moment = &spectra.moments[n * spectra.moments.len() / shown];
        for (c, &db) in moment.iter().enumerate() {
            glow[row(db) as usize * W + c] += 0.05;
        }
    }

    let curve: Vec<f32> = (0..COLUMNS)
        .map(|c| row(spectra.start[c] * 0.6 + spectra.average[c] * 0.4))
        .collect();
    // Hairlines hang from the curve, each column with its own brightness.
    for (c, &from) in curve.iter().enumerate() {
        let hair = 0.35 + (rng.unit() as f32).powf(2.2) * 1.3;
        for y in from.ceil() as usize..H {
            let depth = (y as f32 - from) / height;
            glow[y * W + c] += hair * (0.22 * (-depth * 3.2).exp() + 0.035);
        }
    }
    // The curve itself.
    for c in 0..COLUMNS - 1 {
        let (a, b) = (curve[c] as usize, curve[c + 1] as usize);
        for y in a.min(b).saturating_sub(1)..(a.max(b) + 2).min(H) {
            glow[y * W + c] += 1.6;
        }
    }
    (glow, curve)
}

/// The title and the line under it, each as a picture of how much of every
/// pixel the letters cover. They go at the lower left, inside the body of
/// the spectrum; if there is no body there, as with noise that rises, at
/// the upper left.
fn words(title: &str, line: &str, curve: &[f32]) -> Result<(Vec<f32>, Vec<f32>), String> {
    let sizes = Sizes {
        title: TITLE_SIZE,
        line: LINE_SIZE,
        left: WORDS_LEFT,
        wrap: WORDS_WIDTH,
    };
    letters(title, line, &sizes, |width, height| {
        let span = |x: f32| (x as usize).min(curve.len() - 1);
        let under = &curve[span(WORDS_LEFT)..=span(WORDS_LEFT + width)];
        let share = |f: &dyn Fn(f32) -> bool| {
            under.iter().filter(|&&y| f(y)).count() as f32 / under.len() as f32
        };
        let low = WORDS_BOTTOM - height;
        let inside_body = share(&|y| y < low);
        let clear_above = share(&|y| y > WORDS_TOP + height);
        if inside_body < 0.35 && clear_above > 0.8 {
            WORDS_TOP
        } else {
            low
        }
    })
}

/// How large the words are and where their lines start and wrap.
pub(super) struct Sizes {
    pub title: f32,
    pub line: f32,
    pub left: f32,
    pub wrap: f32,
}

/// Draws `title` in capitals and `line` under it, each as a picture of how
/// much of every pixel the letters cover. `top` is asked where the words
/// start, given the title's width and the height of both together.
pub(super) fn letters(
    title: &str,
    line: &str,
    sizes: &Sizes,
    top: impl Fn(f32, f32) -> f32,
) -> Result<(Vec<f32>, Vec<f32>), String> {
    let mut screen = Offscreen::new([W as u32, H as u32], 1.0)?;
    let title = title.to_uppercase();
    let gap = sizes.line * 0.55;
    let mut line_at = pos2(sizes.left, 0.0);
    let mut picture = |screen: &mut Offscreen, draw_title: bool| -> Result<Vec<f32>, String> {
        let mut pixels = Vec::with_capacity(W * H * 4);
        screen.frame(0.0, &mut pixels, |ui| {
            let painter = ui.painter();
            if !draw_title {
                let font = FontId::monospace(sizes.line);
                painter.text(line_at, egui::Align2::LEFT_TOP, line, font, Color32::WHITE);
                return;
            }
            let font = FontId::proportional(sizes.title);
            let mut job = LayoutJob::simple(title.clone(), font, Color32::WHITE, sizes.wrap);
            job.sections[0].format.line_height = Some(sizes.title * 0.92);
            let galley = painter.layout_job(job);
            let size = galley.size();
            let top = top(size.x, size.y + gap + sizes.line);
            line_at = pos2(sizes.left + 4.0, top + size.y + gap);
            painter.galley(pos2(sizes.left, top), galley, Color32::WHITE);
        })?;
        Ok(pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[0] as f32 / 255.0)
            .collect())
    };
    let mut title = picture(&mut screen, true)?;
    let mut line = picture(&mut screen, false)?;
    // The app's typeface is a light one; a thumbnail wants weight.
    thicken(
        &mut title,
        (sizes.title * 5.0 / TITLE_SIZE).round() as usize,
    );
    blur(&mut title, 1);
    thicken(&mut line, 1);
    Ok((title, line))
}

/// The words as light, and how much of the picture behind stays (1 is all
/// of it): smeared along the rows like a worn tube, each row with its own
/// brightness, with scan lines and a small bloom.
pub(super) fn lit(
    title: &[f32],
    line: &[f32],
    title_size: f32,
    rng: &mut Rng,
) -> (Vec<f32>, Vec<f32>) {
    let smeared = blur_rows(title, (title_size / 12.0) as usize);
    let mut text = vec![0f32; W * H];
    for y in 0..H {
        let strength = 0.6 + 0.4 * rng.unit() as f32;
        for x in 0..W {
            let i = y * W + x;
            text[i] = title[i].max(smeared[i] * 0.8) * strength + line[i] * 0.9;
        }
    }
    // The picture is darker behind the words, so that they can be read.
    let mut shade: Vec<f32> = text.iter().map(|v| v.min(1.0)).collect();
    blur(&mut shade, (title_size / 7.0) as usize);
    let stays = shade.iter().map(|s| 1.0 - (s * 1.7).min(0.85)).collect();

    scan_lines(&mut text);
    let text = bloom(
        &text.iter().map(|v| v * 1.5).collect::<Vec<_>>(),
        &[(3, 0.35 / 1.5), (16, 0.3 / 1.5)],
    );
    (text, stays)
}

/// How bright a pixel of the words comes out: far past full, so that the
/// letters are solid and their edges hard.
pub(super) fn exposed(text: f32, grain: f32) -> f32 {
    1.0 - (-(text * grain).max(0.0) * 1.9).exp()
}

/// Every pixel becomes the brightest within `radius` of it.
fn thicken(picture: &mut [f32], radius: usize) {
    let source = picture.to_vec();
    let mut rows = vec![0f32; W * H];
    for y in 0..H {
        for x in 0..W {
            let span = &source[y * W + x.saturating_sub(radius)..y * W + (x + radius + 1).min(W)];
            rows[y * W + x] = span.iter().fold(0.0, |a: f32, &b| a.max(b));
        }
    }
    for y in 0..H {
        for x in 0..W {
            let mut most = 0f32;
            for yy in y.saturating_sub(radius)..(y + radius + 1).min(H) {
                most = most.max(rows[yy * W + x]);
            }
            picture[y * W + x] = most;
        }
    }
}

/// Every third line is dimmer, as on a tube.
pub(super) fn scan_lines(picture: &mut [f32]) {
    for (y, row) in picture.chunks_mut(W).enumerate() {
        if y % 3 == 2 {
            row.iter_mut().for_each(|v| *v *= 0.55);
        }
    }
}

/// The picture plus blurred copies of itself: `(radius, strength)` each.
pub(super) fn bloom(picture: &[f32], halos: &[(usize, f32)]) -> Vec<f32> {
    let mut out = picture.to_vec();
    for &(radius, strength) in halos {
        let mut halo = picture.to_vec();
        blur(&mut halo, radius);
        for (o, h) in out.iter_mut().zip(&halo) {
            *o += h * strength;
        }
    }
    out
}

/// A soft blur: three passes of a box, along rows and along columns.
pub(super) fn blur(picture: &mut [f32], radius: usize) {
    let reach = (radius as f32 * 1.2).max(1.0) as usize;
    let mut column = vec![0f32; H];
    for _ in 0..3 {
        for row in picture.chunks_mut(W) {
            box_blur(row, reach);
        }
        for x in 0..W {
            for y in 0..H {
                column[y] = picture[y * W + x];
            }
            box_blur(&mut column, reach);
            for y in 0..H {
                picture[y * W + x] = column[y];
            }
        }
    }
}

/// A copy blurred along its rows only.
fn blur_rows(picture: &[f32], radius: usize) -> Vec<f32> {
    let mut out = picture.to_vec();
    for row in out.chunks_mut(W) {
        box_blur(row, radius.max(1));
    }
    out
}

/// Each value becomes the mean of those within `reach` of it; past the ends
/// there is nothing.
fn box_blur(line: &mut [f32], reach: usize) {
    let source = line.to_vec();
    let width = (2 * reach + 1) as f32;
    let mut sum: f32 = source[..reach.min(source.len())].iter().sum();
    for i in 0..source.len() {
        if i + reach < source.len() {
            sum += source[i + reach];
        }
        if i > reach {
            sum -= source[i - reach - 1];
        }
        line[i] = sum / width;
    }
}

/// Close enough to a bell curve for film grain.
pub(super) fn gaussian(rng: &mut Rng) -> f32 {
    ((0..4).map(|_| rng.unit()).sum::<f64>() - 2.0) as f32 * 3f32.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_blur_keeps_what_is_flat_and_spreads_a_point() {
        let mut flat = vec![1.0; 50];
        box_blur(&mut flat, 3);
        assert!((flat[25] - 1.0).abs() < 1e-6);

        let mut point = vec![0.0; 50];
        point[25] = 7.0;
        box_blur(&mut point, 3);
        assert!((point.iter().sum::<f32>() - 7.0).abs() < 1e-4);
        assert!((point[22] - 1.0).abs() < 1e-6 && point[21] == 0.0);
    }

    #[test]
    fn a_tone_shows_up_at_its_pitch() {
        let rate = 48000;
        let tone: Vec<f32> = (0..rate * 2)
            .map(|i| (i as f32 * 1000.0 / rate as f32 * std::f32::consts::TAU).sin())
            .collect();
        let spectra = Spectra::measure(&tone, rate as u32);
        let loudest = (0..COLUMNS)
            .max_by(|&a, &b| spectra.average[a].total_cmp(&spectra.average[b]))
            .unwrap();
        // 1 kHz is 1.7 of the plot's three decades from the left.
        let expected = 1.699 / 3.0 * (COLUMNS - 1) as f32;
        assert!((loudest as f32 - expected).abs() < 3.0, "{loudest}");
    }
}
