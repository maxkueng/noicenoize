//! noicenoize for the Linux desktop.
//!
//! `--play` starts playing on launch. `--touch` previews the phone layout
//! in a phone-sized window. `NOICENOIZE_SCREENSHOT=out.png` saves a
//! screenshot and quits (see `screenshot.rs`).

mod screenshot;

use eframe::egui::{self, ViewportBuilder};
use noicenoize_app::{NoiseApp, Platform};
use screenshot::WithScreenshot;
use std::path::PathBuf;

fn main() -> eframe::Result {
    log::set_logger(&StderrLog).expect("no other logger is installed");
    log::set_max_level(log::LevelFilter::Warn);

    let has_flag = |flag: &str| std::env::args().any(|a| a == flag);
    let (autoplay, touch) = (has_flag("--play"), has_flag("--touch"));
    let screenshot = std::env::var_os("NOICENOIZE_SCREENSHOT").map(PathBuf::from);

    let mut viewport = ViewportBuilder::default()
        .with_title("noicenoize")
        .with_app_id("noicenoize");
    viewport = if touch {
        viewport.with_inner_size([412.0, 892.0])
    } else if screenshot.is_some() {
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
            let mut app = NoiseApp::new(cc, platform(touch));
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

/// Settings in `$XDG_CONFIG_HOME/noicenoize` (usually `~/.config`), exports
/// in `~/Music/noicenoize`.
fn platform(touch: bool) -> Platform {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".config")));
    let home = home.unwrap_or_else(|| PathBuf::from("."));
    let music = home.join("Music");
    Platform {
        settings_file: config.map(|c| c.join("noicenoize").join("state.json")),
        export_dir: if music.is_dir() { music } else { home }.join("noicenoize"),
        output_picker: true,
        touch,
    }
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
