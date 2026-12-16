//! The last 30 seconds of the spectrum, newest on top.

use super::Scene;
use super::scale::{FREQ_TICKS, POINTS, freq_x};
use super::style::{LABEL, PANEL_BG, heat, label_font};
use eframe::egui::{
    self, Align2, Color32, ColorImage, Rect, Stroke, TextureHandle, TextureOptions, pos2,
};

const ROWS: usize = 300;
const ROW_SECS: f64 = 0.1;
/// The dB/Hz range mapped onto the color scale.
const DB_LO: f32 = -130.0;
const DB_HI: f32 = -25.0;

pub struct Waterfall {
    /// Ring of rows, each [`POINTS`] values from 0 to 1. `head` is the newest.
    rows: Vec<f32>,
    head: usize,
    /// Spectrum frames collected for the next row.
    acc: Vec<f32>,
    acc_frames: u32,
    acc_secs: f64,
    tex: Option<TextureHandle>,
}

impl Waterfall {
    pub fn new() -> Self {
        Self {
            rows: vec![0.0; POINTS * ROWS],
            head: 0,
            acc: vec![0.0; POINTS],
            acc_frames: 0,
            acc_secs: 0.0,
            tex: None,
        }
    }

    /// Adds a spectrum frame (dB/Hz) that covers `dt` seconds.
    pub fn push(&mut self, spectrum: &[f32], dt: f64) {
        for (acc, db) in self.acc.iter_mut().zip(spectrum) {
            *acc += db;
        }
        self.acc_frames += 1;

        self.acc_secs += dt;
        let mut pushed = false;
        while self.acc_secs >= ROW_SECS {
            pushed = true;
            self.acc_secs -= ROW_SECS;
            self.head = (self.head + ROWS - 1) % ROWS;
            let row = &mut self.rows[self.head * POINTS..(self.head + 1) * POINTS];
            let n = self.acc_frames.max(1) as f32;
            for (px, acc) in row.iter_mut().zip(&self.acc) {
                *px = ((acc / n - DB_LO) / (DB_HI - DB_LO)).clamp(0.0, 1.0);
            }
        }
        if pushed {
            self.acc.fill(0.0);
            self.acc_frames = 0;
        }
    }

    pub fn paint(&mut self, ui: &egui::Ui, rect: Rect, plot_x: (f32, f32), scene: &Scene) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, PANEL_BG);
        let plot = Rect::from_min_max(
            pos2(plot_x.0, rect.top() + 8.0),
            pos2(plot_x.1, rect.bottom() - 8.0),
        );

        let st = scene.style;
        let lut: Vec<Color32> = (0..256)
            .map(|i| heat((i as f32 / 255.0).powf(st.waterfall_gamma), &st))
            .collect();
        let mut pixels = Vec::with_capacity(POINTS * ROWS);
        for k in 0..ROWS {
            let r = (self.head + k) % ROWS;
            pixels.extend(
                self.rows[r * POINTS..(r + 1) * POINTS]
                    .iter()
                    .map(|&v| lut[(v * 255.0) as usize]),
            );
        }
        let image = ColorImage::new([POINTS, ROWS], pixels);
        let tex = match &mut self.tex {
            Some(t) => {
                t.set(image, TextureOptions::LINEAR);
                t
            }
            None => self.tex.insert(ui.ctx().load_texture(
                "waterfall",
                image,
                TextureOptions::LINEAR,
            )),
        };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(tex.id(), plot, uv, Color32::WHITE);

        let grid = Stroke::new(1.0, Color32::from_white_alpha(14));
        for (f, _) in FREQ_TICKS {
            if f <= scene.f_max {
                let x = freq_x(plot, f, scene.f_max);
                painter.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], grid);
            }
        }
        let label = LABEL;
        let font = label_font();
        let secs = ROWS as f64 * ROW_SECS;
        for (frac, t) in [
            (0.0, "now".to_string()),
            (0.5, format!("-{:.0}s", secs / 2.0)),
            (1.0, format!("-{secs:.0}s")),
        ] {
            let y = plot.top() + plot.height() * frac;
            let align = match frac {
                0.0 => Align2::RIGHT_TOP,
                1.0 => Align2::RIGHT_BOTTOM,
                _ => Align2::RIGHT_CENTER,
            };
            painter.text(pos2(plot.left() - 6.0, y), align, t, font.clone(), label);
        }
    }
}
