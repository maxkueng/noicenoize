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

fn slug(name: &str) -> String {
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

    let mut engine = Engine::new(req.params, fs as f64);
    engine.set_gate(1.0);
    engine.preroll(4.0);

    let total = (req.seconds * fs as f64) as usize;
    let xfade = if req.seamless_loop {
        (3 * fs as usize).min(total / 4)
    } else {
        0
    };

    let mut head = vec![0f32; xfade * 2];
    engine.render(&mut head, 1.0);

    let mut buf = vec![0f32; 4096 * 2];
    let body = total - xfade;
    let mut done = 0usize;
    while done < body {
        if job.cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let n = (body - done).min(4096);
        engine.render(&mut buf[..n * 2], 1.0);
        for &x in &buf[..n * 2] {
            sink.write(x).map_err(|e| e.to_string())?;
        }
        done += n;
        job.progress.store(
            (done as f64 / total as f64 * 1000.0) as u32,
            Ordering::Relaxed,
        );
    }

    let mut tail = vec![0f32; xfade * 2];
    engine.render(&mut tail, 1.0);
    for i in 0..xfade {
        let th = 0.5 * std::f64::consts::PI * (i as f64 + 0.5) / xfade as f64;
        let (fade_in, fade_out) = (th.sin() as f32, th.cos() as f32);
        for c in 0..2 {
            let k = i * 2 + c;
            sink.write(tail[k] * fade_out + head[k] * fade_in)
                .map_err(|e| e.to_string())?;
        }
    }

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
