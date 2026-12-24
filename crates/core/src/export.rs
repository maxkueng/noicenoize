//! Renders a sound to a WAV file on a background thread.

use noicenoize_dsp::{Engine, Params, Rng, seed};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Format {
    Pcm16,
    Pcm24,
    Float32,
}

impl Format {
    pub const ALL: [Format; 3] = [Format::Pcm16, Format::Pcm24, Format::Float32];

    pub fn label(self) -> &'static str {
        match self {
            Format::Pcm16 => "16-bit PCM (dithered)",
            Format::Pcm24 => "24-bit PCM",
            Format::Float32 => "32-bit float",
        }
    }

    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Format::Pcm16 => 2,
            Format::Pcm24 => 3,
            Format::Float32 => 4,
        }
    }
}

/// A running or finished export, shared with the thread doing it.
pub struct Job {
    /// 0 to 1000.
    pub progress: AtomicU32,
    pub cancel: AtomicBool,
    pub result: Mutex<Option<Result<PathBuf, String>>>,
}

pub struct Request {
    pub params: Params,
    pub sample_rate: u32,
    pub seconds: f64,
    pub format: Format,
    /// Crossfade the end into the start, so the file can repeat without a click.
    pub seamless_loop: bool,
    pub path: PathBuf,
}

impl Request {
    /// Size of the finished file, give or take its header.
    pub fn megabytes(&self) -> f64 {
        self.seconds * self.sample_rate as f64 * 2.0 * self.format.bytes_per_sample() as f64 / 1e6
    }
}

/// A file name that says what is in the file and is new every second,
/// e.g. `deep-red-60min-1766000000.wav`.
pub fn file_name(preset: &str, minutes: f64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("{}-{}min-{now}.wav", slug(preset), minutes.round() as u64)
}

/// `name` as part of a file name: lower-case letters, digits and dashes.
pub fn slug(name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    if slug.trim_matches('-').is_empty() {
        "noise".into()
    } else {
        slug
    }
}

/// Starts the export on its own thread. A failed or cancelled export leaves no file.
pub fn spawn(req: Request) -> Arc<Job> {
    let job = Arc::new(Job {
        progress: AtomicU32::new(0),
        cancel: AtomicBool::new(false),
        result: Mutex::new(None),
    });
    let j = job.clone();
    std::thread::spawn(move || {
        let r = run(&req, &j);
        if r.is_err() {
            let _ = std::fs::remove_file(&req.path);
        }
        *j.result.lock().unwrap() = Some(r.map(|_| req.path.clone()));
    });
    job
}

struct Sink {
    w: hound::WavWriter<std::io::BufWriter<std::fs::File>>,
    format: Format,
    rng: Rng,
}

impl Sink {
    fn write(&mut self, x: f32) -> Result<(), hound::Error> {
        match self.format {
            Format::Float32 => self.w.write_sample(x),
            Format::Pcm24 => self.w.write_sample(
                (x as f64 * 8_388_607.0)
                    .round()
                    .clamp(-8_388_608.0, 8_388_607.0) as i32,
            ),
            Format::Pcm16 => {
                let tpdf = self.rng.unit() - self.rng.unit();
                let v = (x as f64 * 32767.0 + tpdf).round().clamp(-32768.0, 32767.0);
                self.w.write_sample(v as i16)
            }
        }
    }
}

/// Seconds of the end that a seamless loop blends into its start.
const CROSSFADE_SECS: usize = 3;

/// Renders `seconds` of `params` from start to end, as fast as it goes.
/// `out` gets it in interleaved stereo pieces, with how much is done (0 to 1).
///
/// With `seamless_loop` the result can repeat without a seam: swells and
/// drift are laid out to come round exactly at the end, and the noise of
/// the last few seconds is crossfaded into what came just before the start.
///
/// A known imperfection: two noises mixed are as loud as one but spread
/// differently. Their samples bunch towards the middle and their peaks
/// reach up to 40% further. Noise that is hardly filtered (White) has
/// evenly spread samples, so for the length of the crossfade its stereo
/// view loses its sharp edge, and its loudest peak, which sets the volume
/// of a video, is higher than the rest of the loop needs. Closing the loop
/// without a crossfade (noise that itself repeats, filters settled into
/// it) would mend both.
pub fn render(
    params: &Params,
    sample_rate: u32,
    seconds: f64,
    seamless_loop: bool,
    cancel: &AtomicBool,
    mut out: impl FnMut(&[f32], f64) -> Result<(), String>,
) -> Result<(), String> {
    let fs = sample_rate as usize;
    let total = (seconds * fs as f64) as usize;
    let mut engine = Engine::new(*params, fs as f64);
    engine.set_gate(1.0);
    let xfade = if seamless_loop {
        engine.set_loop(total as f64 / fs as f64);
        (CROSSFADE_SECS * fs).min(total / 4)
    } else {
        0
    };
    engine.preroll(4.0);

    let mut head = vec![0f32; xfade * 2];
    engine.render(&mut head, 1.0);

    let mut buf = vec![0f32; 4096 * 2];
    let body = total - xfade;
    let mut done = 0usize;
    while done < body {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let n = (body - done).min(4096);
        engine.render(&mut buf[..n * 2], 1.0);
        done += n;
        out(&buf[..n * 2], done as f64 / total.max(1) as f64)?;
    }

    let mut tail = vec![0f32; xfade * 2];
    engine.render(&mut tail, 1.0);
    for (i, (t, h)) in tail
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(head.as_chunks::<2>().0)
        .enumerate()
    {
        let th = 0.5 * std::f64::consts::PI * (i as f64 + 0.5) / xfade as f64;
        let (fade_in, fade_out) = (th.sin() as f32, th.cos() as f32);
        t[0] = t[0] * fade_out + h[0] * fade_in;
        t[1] = t[1] * fade_out + h[1] * fade_in;
    }
    out(&tail, 1.0)
}

fn run(req: &Request, job: &Job) -> Result<(), String> {
    let fs = req.sample_rate;
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: fs,
        bits_per_sample: req.format.bytes_per_sample() as u16 * 8,
        sample_format: match req.format {
            Format::Pcm16 | Format::Pcm24 => hound::SampleFormat::Int,
            Format::Float32 => hound::SampleFormat::Float,
        },
    };
    if let Some(dir) = req.path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let w = hound::WavWriter::create(&req.path, spec).map_err(|e| e.to_string())?;
    let mut sink = Sink {
        w,
        format: req.format,
        rng: Rng::new(seed()),
    };

    render(
        &req.params,
        fs,
        req.seconds,
        req.seamless_loop,
        &job.cancel,
        |chunk, done| {
            for &x in chunk {
                sink.write(x).map_err(|e| e.to_string())?;
            }
            job.progress
                .store((done * 1000.0) as u32, Ordering::Relaxed);
            Ok(())
        },
    )?;

    sink.w.finalize().map_err(|e| e.to_string())?;
    job.progress.store(1000, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_plain_ascii() {
        assert_eq!(slug("Deep Red (YT 6h)"), "deep-red--yt-6h-");
        assert_eq!(slug("…"), "noise");
        assert!(file_name("Ocean", 59.6).starts_with("ocean-60min-"));
    }

    #[test]
    fn swells_come_round_at_the_end_of_a_loop() {
        // White noise, so that loudness over a short stretch is steady
        // enough to read the swell from.
        let params = Params {
            color: 0.0,
            hp_on: false,
            lp_on: false,
            waves_depth: 1.0,
            waves_period_s: 5.0,
            ..Params::default()
        };
        // Loudness in steps of 50 ms, averaged over several takes: the noise
        // is different in each and evens out, the swell is the same in all.
        const TAKES: usize = 16;
        let step = 2400 * 2;
        let mut power = vec![0.0f32; 31 * 20];
        for _ in 0..TAKES {
            let mut s = Vec::new();
            render(
                &params,
                48000,
                31.0,
                true,
                &AtomicBool::new(false),
                |x, _| {
                    s.extend_from_slice(x);
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(s.len(), 48000 * 31 * 2);
            for (sum, v) in power.iter_mut().zip(s.chunks_exact(step)) {
                *sum += v.iter().map(|x| x * x).sum::<f32>() / step as f32;
            }
        }
        // Going round the end, the loudness never changes faster than it
        // does anywhere else in a swell.
        let level: Vec<f32> = power.iter().map(|p| (p / TAKES as f32).sqrt()).collect();
        let loudest = level.iter().cloned().fold(0.0, f32::max);
        let jump = |a: f32, b: f32| (a - b).abs() / loudest;
        let inside = level
            .windows(2)
            .map(|w| jump(w[0], w[1]))
            .fold(0.0, f32::max);
        let across = jump(level[level.len() - 1], level[0]);
        assert!(
            across <= inside,
            "{across} across the seam, {inside} inside"
        );
    }

    #[test]
    fn seamless_loop_has_no_seam() {
        let path = std::env::temp_dir().join(format!("noicenoize-test-{}.wav", std::process::id()));
        let job = spawn(Request {
            params: Params {
                color: 0.0,
                hp_on: false,
                lp_on: false,
                ..Params::default()
            },
            sample_rate: 48000,
            seconds: 20.0,
            format: Format::Float32,
            seamless_loop: true,
            path: path.clone(),
        });
        let r = loop {
            if let Some(r) = job.result.lock().unwrap().take() {
                break r;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        r.unwrap();
        let mut rd = hound::WavReader::open(&path).unwrap();
        let s: Vec<f32> = rd.samples::<f32>().map(|x| x.unwrap()).collect();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(s.len(), 48000 * 20 * 2);

        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        let head = rms(&s[..48000]);
        let tail = rms(&s[s.len() - 48000..]);
        let mid = rms(&s[s.len() / 2..s.len() / 2 + 48000]);
        assert!(
            (head / mid - 1.0).abs() < 0.1 && (tail / mid - 1.0).abs() < 0.1,
            "{head} {mid} {tail}"
        );
    }
}
