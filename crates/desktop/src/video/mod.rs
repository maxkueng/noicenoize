//! `noicenoize export-video`: a long video of a sound with its visuals,
//! made ahead of time instead of recorded.
//!
//! One seamless loop of the sound is rendered, the visuals are drawn from
//! it frame by frame, and `ffmpeg` encodes that and repeats it to the
//! length asked for. Twenty minutes are drawn; ten hours come out.

mod offscreen;
mod thumbnail;

use crate::viz::{Style, Viz};
use eframe::egui;
use noicenoize_core::export;
use noicenoize_core::presets;
use noicenoize_core::settings::Settings;
use noicenoize_dsp::{Params, color_name, db_to_gain};
use offscreen::Offscreen;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

pub const USAGE: &str = "\
noicenoize export-video [options]

Makes a video of a sound with its visuals, for example for YouTube.
Needs ffmpeg.

  --preset NAME        the sound; without it, what the app is set to now
  --hours N            length of the video (default 10)
  --loop-minutes N     length of the part that repeats (default 20)
  --fps N              frames per second: 24, 25, 30, 50 or 60 (default 30)
  --height N           picture height in pixels, 16:9 (default 1080)
  -o, --out FILE.mp4   where to write it (default: here, named after the
                       preset and length, like ocean-10h.mp4)
  --thumbnail-only     make the thumbnail and not the video

A thumbnail for the video is written next to it, like ocean-10h.png.";

/// Everything is rendered at this rate; it is what video sound uses.
const SAMPLE_RATE: u32 = 48000;
/// The visuals are run on this much of the loop's end before the first
/// frame, so the waterfall is already full of what leads up to it.
const WARM_UP_SECS: u64 = 35;
/// Around the visuals, as the app's window has it.
/// The loudest moment of the video comes this close to full scale. The
/// volume the app is set to plays no part: whoever watches has their own.
const PEAK_DB: f64 = -2.0;
const BACKGROUND: egui::Color32 = egui::Color32::from_gray(27);
const MARGIN: i8 = 8;

struct Job {
    title: String,
    caption: String,
    /// The two lines of words on the thumbnail.
    thumbnail: [String; 2],
    thumbnail_only: bool,
    params: Params,
    style: Style,
    total_secs: f64,
    loop_secs: u64,
    fps: u32,
    size: [u32; 2],
    out: PathBuf,
}

/// Runs the command. `args` are those after `export-video`.
pub fn run(args: &[String], settings_file: Option<&Path>) -> Result<(), String> {
    let job = parse(args, settings_file)?;
    if !job.thumbnail_only
        && Command::new("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_err()
    {
        return Err("ffmpeg was not found; install it to export video".into());
    }
    if let Some(dir) = job.out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let parts = job.out.with_extension("parts");
    std::fs::create_dir_all(&parts).map_err(|e| format!("{}: {e}", parts.display()))?;
    let result = export_video(&job, &parts);
    let _ = std::fs::remove_dir_all(&parts);
    if result.is_err() {
        let _ = std::fs::remove_file(&job.out);
    }
    result?;
    if !job.thumbnail_only {
        eprintln!("{}", job.out.display());
    }
    eprintln!("{}", job.out.with_extension("png").display());
    Ok(())
}

fn parse(args: &[String], settings_file: Option<&Path>) -> Result<Job, String> {
    let settings = settings_file.map(Settings::load).unwrap_or_default();
    let (mut hours, mut loop_minutes, mut fps, mut height) = (10.0, 20.0, 30u32, 1080u32);
    let mut preset = None;
    let mut out = None;
    let mut thumbnail_only = false;

    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = |what: &str| {
            args.next()
                .ok_or_else(|| format!("{arg} needs {what} after it"))
        };
        fn number<T: std::str::FromStr>(name: &str, text: &str) -> Result<T, String> {
            text.parse()
                .map_err(|_| format!("{name}: {text:?} is not a number"))
        }
        match arg.as_str() {
            "--preset" => preset = Some(value("a preset's name")?.clone()),
            "--hours" => hours = number(arg, value("a number")?)?,
            "--loop-minutes" => loop_minutes = number(arg, value("a number")?)?,
            "--fps" => fps = number(arg, value("a number")?)?,
            "--height" => height = number(arg, value("a number")?)?,
            "-o" | "--out" => out = Some(PathBuf::from(value("a file name")?)),
            "--thumbnail-only" => thumbnail_only = true,
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            other => return Err(format!("unexpected {other:?}; the file goes after -o")),
        }
    }

    let (name, params) = match preset {
        None => (
            settings.preset_name.trim_end_matches('*').to_string(),
            settings.params,
        ),
        Some(wanted) => {
            let all = presets::builtin();
            let found = all
                .iter()
                .chain(&settings.presets)
                .find(|p| p.name.eq_ignore_ascii_case(&wanted))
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
                })?;
            (found.name.clone(), found.params)
        }
    };

    if !(hours > 0.0 && hours <= 24.0) {
        return Err("--hours must be more than 0 and at most 24".into());
    }
    if !(1.0..=120.0).contains(&loop_minutes) {
        return Err("--loop-minutes must be between 1 and 120".into());
    }
    if ![24, 25, 30, 50, 60].contains(&fps) {
        return Err("--fps must be 24, 25, 30, 50 or 60".into());
    }
    if !(360..=4320).contains(&height) || height % 2 != 0 {
        return Err("--height must be an even number between 360 and 4320".into());
    }
    if hours > 12.0 {
        eprintln!("note: YouTube takes videos of up to 12 hours");
    }

    let total_secs = (hours * 3600.0_f64).round();
    let loop_secs = ((loop_minutes * 60.0_f64).round()).min(total_secs).max(1.0) as u64;
    let length = if hours >= 1.0 {
        format!("{hours}h")
    } else {
        format!("{:.0}min", hours * 60.0)
    };
    let out = out.unwrap_or_else(|| PathBuf::from(format!("{}-{length}.mp4", export::slug(&name))));
    Ok(Job {
        title: format!("{name} · {}", color_name(params.color)),
        caption: params.summary(),
        thumbnail: thumbnail_words(&name, params.color, hours),
        thumbnail_only,
        params,
        style: Style::of(&settings.look, params.color).for_video(),
        total_secs,
        loop_secs,
        fps,
        size: [(height * 16 / 9).next_multiple_of(2), height],
        out,
    })
}

/// The thumbnail's title and the line under it: the preset, then the kind
/// of noise and the length. `Ocean` gives `Ocean` and `BROWN NOISE · 10 HOURS`.
fn thumbnail_words(name: &str, color: f64, hours: f64) -> [String; 2] {
    let amount = |n: f64, unit: &str| {
        let n = (n * 10.0).round() / 10.0;
        format!("{n} {unit}{}", if n == 1.0 { "" } else { "S" })
    };
    let length = if hours >= 1.0 {
        amount(hours, "HOUR")
    } else {
        amount((hours * 60.0).round(), "MINUTE")
    };
    // "brown / red" is brown noise.
    let kind = color_name(color).split(' ').next().unwrap_or_default();
    if name.trim().is_empty() {
        [format!("{kind} noise"), length]
    } else if name.eq_ignore_ascii_case(kind) {
        // "White" does not need "white noise" under it.
        [name.to_string(), length]
    } else {
        let kind = kind.to_uppercase();
        [name.to_string(), format!("{kind} NOISE · {length}")]
    }
}

fn export_video(job: &Job, parts: &Path) -> Result<(), String> {
    let sound = parts.join("loop.f32");
    let picture = parts.join("loop.mp4");

    if job.thumbnail_only {
        eprintln!("{}: the thumbnail", job.title);
    } else {
        eprintln!(
            "{}: {} of sound, then its picture, repeated to {}",
            job.title,
            clock(job.loop_secs as f64),
            clock(job.total_secs)
        );
    }
    let peak = render_sound(job, &sound)?;
    let gain_db = PEAK_DB - 20.0 * peak.max(1e-6).log10();
    let [title, line] = &job.thumbnail;
    let png = job.out.with_extension("png");
    thumbnail::write(&sound, SAMPLE_RATE, job.style.tint, title, line, &png)?;
    if job.thumbnail_only {
        return Ok(());
    }
    render_picture(job, &sound, gain_db, &picture)?;

    progress("joining", 0.0);
    let repeats = (job.total_secs / job.loop_secs as f64).ceil() as u64;
    let again = (repeats - 1).to_string();
    let mut ffmpeg = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-nostats"])
        .args(["-progress", "pipe:1"])
        .args(["-stream_loop", &again, "-i"])
        .arg(&picture)
        .args(["-stream_loop", &again])
        .args([
            "-f",
            "f32le",
            "-ar",
            &SAMPLE_RATE.to_string(),
            "-ac",
            "2",
            "-i",
        ])
        .arg(&sound)
        .args(["-map", "0:v", "-map", "1:a", "-c:v", "copy"])
        .args(["-af", &format!("volume={gain_db:.3}dB")])
        .args(["-c:a", "aac", "-b:a", "320k"])
        .args(["-t", &job.total_secs.to_string()])
        .args(["-movflags", "+faststart"])
        .arg(&job.out)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    // ffmpeg reports how far into the video it is, a few times a second.
    let report = BufReader::new(ffmpeg.stdout.take().expect("stdout is piped"));
    for line in report.lines().map_while(Result::ok) {
        if let Some(micros) = line.strip_prefix("out_time_us=") {
            let secs = micros.trim().parse::<f64>().unwrap_or(0.0) / 1e6;
            // The last percent is for moving the index to the front of the file.
            progress("joining", (secs / job.total_secs).clamp(0.0, 0.99));
        }
    }
    let status = ffmpeg.wait().map_err(|e| format!("ffmpeg: {e}"))?;
    progress("joining", 1.0);
    eprintln!();
    if !status.success() {
        return Err("ffmpeg could not put the video together".into());
    }
    Ok(())
}

/// Writes the loop's sound as raw 32-bit float stereo, at the volume the
/// settings have. Returns its highest peak (1 is full scale).
fn render_sound(job: &Job, path: &Path) -> Result<f64, String> {
    let io = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut file = BufWriter::new(File::create(path).map_err(io)?);
    let mut peak = 0f32;
    export::render(
        &job.params,
        SAMPLE_RATE,
        job.loop_secs as f64,
        true,
        &AtomicBool::new(false),
        |chunk, done| {
            for x in chunk {
                peak = peak.max(x.abs());
                file.write_all(&x.to_le_bytes()).map_err(io)?;
            }
            progress("sound", done);
            Ok(())
        },
    )?;
    file.flush().map_err(io)?;
    eprintln!();
    Ok(peak as f64)
}

/// The loop's picture: draws every frame from the sound, turned up by
/// `gain_db` as it will be in the video, and has ffmpeg encode them.
fn render_picture(job: &Job, sound: &Path, gain_db: f64, path: &Path) -> Result<(), String> {
    let gain = db_to_gain(gain_db) as f32;
    let params = Params {
        volume_db: job.params.volume_db + gain_db,
        ..job.params
    };
    let fs = SAMPLE_RATE as u64;
    let step = (fs / job.fps as u64) as usize;
    let dt = 1.0 / job.fps as f64;
    let [width, height] = job.size;
    let mut screen = Offscreen::new(job.size, 2.0 * height as f32 / 1080.0)?;
    let mut viz = Viz::default();

    let io = |e: std::io::Error| format!("{}: {e}", sound.display());
    let mut sound = BufReader::new(File::open(sound).map_err(io)?);
    let (mut bytes, mut left, mut right) =
        (vec![0u8; step * 8], vec![0f32; step], vec![0f32; step]);
    let mut listen = |sound: &mut BufReader<File>, viz: &mut Viz| -> Result<(), String> {
        sound.read_exact(&mut bytes).map_err(io)?;
        for (i, frame) in bytes.as_chunks::<8>().0.iter().enumerate() {
            left[i] = gain * f32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]);
            right[i] = gain * f32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);
        }
        viz.feed(&left, &right, &params, fs as f64, dt);
        Ok(())
    };

    // What the visuals remember at the first frame is the end of the loop.
    let warm_up = WARM_UP_SECS.min(job.loop_secs);
    sound
        .seek(SeekFrom::Start((job.loop_secs - warm_up) * fs * 8))
        .map_err(io)?;
    for _ in 0..warm_up * job.fps as u64 {
        listen(&mut sound, &mut viz)?;
        viz.skip_frame();
    }
    sound.seek(SeekFrom::Start(0)).map_err(io)?;

    let fps = job.fps.to_string();
    let mut ffmpeg = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-nostats"])
        .args(["-f", "rawvideo", "-pix_fmt", "rgba"])
        .args(["-s", &format!("{width}x{height}"), "-r", &fps, "-i", "-"])
        .args(["-vf", "scale=out_color_matrix=bt709:out_range=tv"])
        .args(["-colorspace", "bt709", "-color_primaries", "bt709"])
        .args(["-color_trc", "bt709", "-color_range", "tv"])
        .args(["-c:v", "libx264", "-preset", "medium", "-crf", "18"])
        .args(["-pix_fmt", "yuv420p", "-g", &(job.fps * 2).to_string()])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    let mut pipe = ffmpeg.stdin.take().expect("stdin is piped");

    let frames = job.loop_secs * job.fps as u64;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    let mut failed = None;
    for n in 0..frames {
        listen(&mut sound, &mut viz)?;
        pixels.clear();
        screen.frame(n as f64 * dt, &mut pixels, |ui| {
            egui::Frame::NONE
                .fill(BACKGROUND)
                .inner_margin(MARGIN)
                .show(ui, |ui| {
                    viz.show(ui, job.style, &job.title, Some(&job.caption));
                });
        })?;
        if let Err(e) = pipe.write_all(&pixels) {
            failed = Some(e);
            break;
        }
        progress("picture", (n + 1) as f64 / frames as f64);
    }
    drop(pipe);
    eprintln!();
    let status = ffmpeg.wait().map_err(|e| format!("ffmpeg: {e}"))?;
    match failed {
        Some(e) => Err(format!("ffmpeg stopped taking frames: {e}")),
        None if !status.success() => Err("ffmpeg could not encode the picture".into()),
        None => Ok(()),
    }
}

/// One line on stderr that is written over as the work goes on.
fn progress(what: &str, done: f64) {
    thread_local! {
        static LAST: std::cell::Cell<Option<(Instant, u32)>> = const { std::cell::Cell::new(None) };
    }
    let percent = (done * 100.0) as u32;
    let now = Instant::now();
    let due = LAST.get().is_none_or(|(at, shown)| {
        shown != percent && (now - at).as_millis() >= 200 || percent < shown
    });
    if due || done >= 1.0 {
        LAST.set(Some((now, percent)));
        eprint!("\r  {what:8} {percent:3}%");
    }
}

/// `1:23:45` or `20:00`.
fn clock(secs: f64) -> String {
    let s = secs.round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
