//! NoiceNoize for the Linux desktop.
//!
//! `--play` starts playing on launch. `NOICENOIZE_SCREENSHOT=out.png` saves
//! a screenshot and quits (see `screenshot.rs`).

mod app;
mod screenshot;
mod ui;
mod video;
mod viz;

use app::NoiseApp;
use eframe::egui::{self, ViewportBuilder};
use screenshot::WithScreenshot;
use std::path::PathBuf;

fn main() -> eframe::Result {
    log::set_logger(&StderrLog).expect("no other logger is installed");
    log::set_max_level(log::LevelFilter::Warn);

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("export-video") => {
            let (settings_file, _) = paths();
            if let Err(e) = video::run(&args[1..], settings_file.as_deref()) {
                eprintln!("{e}\n\n{}", video::USAGE);
                std::process::exit(1);
            }
            return Ok(());
        }
        Some("export-cover") => {
            let (settings_file, _) = paths();
            if let Err(e) = video::cover::run(&args[1..], settings_file.as_deref()) {
                eprintln!("{e}\n\n{}", video::cover::USAGE);
                std::process::exit(1);
            }
            return Ok(());
        }
        Some("--help" | "-h") => {
            println!(
                "noicenoize [--play]\n\n{}\n\n{}",
                video::USAGE,
                video::cover::USAGE
            );
            return Ok(());
        }
        _ => {}
    }

    let autoplay = std::env::args().any(|a| a == "--play");
    let screenshot = std::env::var_os("NOICENOIZE_SCREENSHOT").map(PathBuf::from);

    let mut viewport = ViewportBuilder::default()
        .with_title("NoiceNoize")
        .with_app_id("noicenoize");
    viewport = if screenshot.is_some() {
        // A fixed size, and a window type that tiling window managers leave alone.
        viewport
            .with_inner_size([1280.0, 800.0])
            .with_resizable(false)
            .with_window_type(egui::X11WindowType::Dialog)
    } else {
        viewport
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([760.0, 480.0])
    };
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "noicenoize",
        options,
        Box::new(move |cc| {
            let (settings_file, export_dir) = paths();
            let mut app = NoiseApp::new(cc, settings_file, export_dir);
            if autoplay {
                app.set_playing(true);
            }
            Ok(match screenshot {
                Some(path) => Box::new(WithScreenshot::new(app, path)),
                None => Box::new(app),
            })
        }),
    )
}

/// The settings file, in `$XDG_CONFIG_HOME/noicenoize` (usually `~/.config`),
/// and the export folder, `~/Music/noicenoize`.
fn paths() -> (Option<PathBuf>, PathBuf) {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".config")));
    let home = home.unwrap_or_else(|| PathBuf::from("."));
    let music = home.join("Music");
    (
        config.map(|c| c.join("noicenoize").join("state.json")),
        if music.is_dir() { music } else { home }.join("noicenoize"),
    )
}

/// Prints noicenoize's own warnings and errors to stderr, and nothing from
/// the libraries it uses.
struct StderrLog;

impl log::Log for StderrLog {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.target().starts_with("noicenoize")
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{}", record.args());
        }
    }

    fn flush(&self) {}
}
