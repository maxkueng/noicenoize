//! `NOICENOIZE_SCREENSHOT=out.png`: let the visuals fill up, save the window
//! as a PNG, quit. This is how `docs/screenshot.png` is made.

use eframe::egui;
use noicenoize_app::NoiseApp;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Long enough for the 30-second waterfall to fill.
const WAIT: Duration = Duration::from_secs(35);

/// Runs the app as usual and takes one screenshot of it.
pub struct WithScreenshot {
    app: NoiseApp,
    path: PathBuf,
    started: Instant,
    requested: bool,
}

impl WithScreenshot {
    pub fn new(app: NoiseApp, path: PathBuf) -> Self {
        Self {
            app,
            path,
            started: Instant::now(),
            requested: false,
        }
    }

    fn write_png(&self, shot: &egui::ColorImage) -> Result<(), String> {
        let [w, h] = shot.size;
        let rgba: Vec<u8> = shot
            .pixels
            .iter()
            .flat_map(|c| c.to_srgba_unmultiplied())
            .collect();
        image::RgbaImage::from_raw(w as u32, h as u32, rgba)
            .ok_or("bad image size")?
            .save(&self.path)
            .map_err(|e| e.to_string())
    }
}

impl eframe::App for WithScreenshot {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let shot = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(shot) = shot {
            match self.write_png(&shot) {
                Ok(()) => eprintln!("screenshot saved to {}", self.path.display()),
                Err(e) => eprintln!("screenshot failed: {e}"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if !self.requested && self.started.elapsed() > WAIT {
            self.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        ctx.request_repaint();

        self.app.ui(ui, frame);
    }
}
