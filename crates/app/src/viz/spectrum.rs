//! The measured spectrum, drawn over the one the settings are designed to give.

use super::Scene;
use super::scale::{DB_BOTTOM, DB_TOP, F_MIN, FREQ_TICKS, POINTS, freq_at, freq_x};
use super::style::{LABEL, PANEL_BG, label_font, mix};
use crate::audio::SCOPE_LEN;
use eframe::egui::{self, Align2, Color32, FontId, Mesh, Pos2, Rect, Shape, Stroke, pos2};
use noicenoize_dsp::{Design, Params, db_to_gain};
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

/// Below this width the legend would run into the title.
const LEGEND_MIN_WIDTH: f32 = 380.0;

/// All curves are in dB/Hz at the [`POINTS`] frequencies of the shared axis.
pub struct Spectrum {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    window_power: f32,
    buf: Vec<Complex<f32>>,
    psd: Vec<f32>,
    /// The latest frame, unsmoothed.
    now: Vec<f32>,
    smooth: Vec<f32>,
    peak: Vec<f32>,
    /// What the current settings should produce.
    design: Vec<f32>,
    design_for: Option<(Params, f64)>,
}

impl Spectrum {
    pub fn new() -> Self {
        let n = SCOPE_LEN;
        let window: Vec<f32> = (0..n)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos())
            .collect();
        Self {
            fft: FftPlanner::new().plan_fft_forward(n),
            window_power: window.iter().map(|w| w * w).sum(),
            window,
            buf: vec![Complex::default(); n],
            psd: vec![0.0; n / 2 + 1],
            now: vec![DB_BOTTOM; POINTS],
            smooth: vec![DB_BOTTOM; POINTS],
            peak: vec![DB_BOTTOM; POINTS],
            design: vec![DB_BOTTOM; POINTS],
            design_for: None,
        }
    }

    /// The latest frame, unsmoothed.
    pub fn now(&self) -> &[f32] {
        &self.now
    }

    /// Something is still visible above the floor.
    pub fn active(&self) -> bool {
        self.smooth.iter().any(|&d| d > DB_BOTTOM + 1.0)
    }

    /// Measures the spectrum of `samples`, the last [`SCOPE_LEN`] frames of output.
    pub fn analyse(&mut self, samples: &[f32], fs: f64, f_max: f64, dt: f64) {
        for ((c, &x), &w) in self.buf.iter_mut().zip(samples).zip(&self.window) {
            *c = Complex::new(x * w, 0.0);
        }
        self.fft.process(&mut self.buf);
        let scale = 2.0 / (fs as f32 * self.window_power);
        for (p, c) in self.psd.iter_mut().zip(&self.buf) {
            *p = c.norm_sqr() * scale;
        }

        // Each point averages the FFT bins in its slice of the log axis, or
        // interpolates where the slice is narrower than a bin.
        let bin_hz = fs / SCOPE_LEN as f64;
        let half = 0.5 * (f_max / F_MIN).ln() / POINTS as f64;
        let k_smooth = 1.0 - (-dt / 0.2).exp() as f32;
        let peak_fall = 6.0 * dt as f32;
        for i in 0..POINTS {
            let center = freq_at(i, f_max);
            let lo = ((center * (-half).exp()) / bin_hz).ceil() as usize;
            let hi = (((center * half.exp()) / bin_hz).floor() as usize).min(self.psd.len() - 1);
            let p = if hi >= lo {
                self.psd[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32
            } else {
                let x = center / bin_hz;
                let k = (x.floor() as usize).min(self.psd.len() - 2);
                let t = (x - k as f64) as f32;
                self.psd[k] * (1.0 - t) + self.psd[k + 1] * t
            };
            let db = (10.0 * p.max(1e-30).log10()).max(DB_BOTTOM);
            self.now[i] = db;
            self.smooth[i] += (db - self.smooth[i]) * k_smooth;
            self.peak[i] = db.max(self.peak[i] - peak_fall);
        }
    }

    /// Recomputes the designed curve if the settings or sample rate changed.
    pub fn set_design(&mut self, params: &Params, fs: f64, f_max: f64) {
        if self.design_for == Some((*params, fs)) {
            return;
        }
        let design = Design::new(params, fs);
        let volume = db_to_gain(params.volume_db).powi(2);
        for (i, d) in self.design.iter_mut().enumerate() {
            let psd = design.psd(freq_at(i, f_max)) * volume;
            *d = (10.0 * psd.max(1e-30).log10()) as f32;
        }
        self.design_for = Some((*params, fs));
    }

    pub fn paint(&self, ui: &egui::Ui, rect: Rect, plot_x: (f32, f32), scene: &Scene) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, PANEL_BG);
        let plot = Rect::from_min_max(
            pos2(plot_x.0, rect.top() + 12.0),
            pos2(plot_x.1, rect.bottom() - 24.0),
        );
        let x_of = |f: f64| freq_x(plot, f, scene.f_max);
        let y_of = |db: f32| {
            plot.top() + plot.height() * ((DB_TOP - db) / (DB_TOP - DB_BOTTOM)).clamp(0.0, 1.0)
        };
        let grid = Stroke::new(1.0, Color32::from_gray(30));
        let label = LABEL;
        let font = label_font();

        for (f, t) in FREQ_TICKS {
            if f > scene.f_max {
                continue;
            }
            let x = x_of(f);
            painter.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], grid);
            painter.text(
                pos2(x, plot.bottom() + 4.0),
                Align2::CENTER_TOP,
                t,
                font.clone(),
                label,
            );
        }
        let mut db = DB_TOP;
        while db >= DB_BOTTOM {
            let y = y_of(db);
            painter.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], grid);
            painter.text(
                pos2(plot.left() - 6.0, y),
                Align2::RIGHT_CENTER,
                format!("{db:.0}"),
                font.clone(),
                label,
            );
            db -= 20.0;
        }

        let xs: Vec<f32> = (0..POINTS).map(|i| x_of(freq_at(i, scene.f_max))).collect();
        let st = scene.style;
        let tint = st.tint;

        let mut mesh = Mesh::default();
        for (i, (&x, &d)) in xs.iter().zip(&self.smooth).enumerate() {
            let y = y_of(d);
            let depth = ((y - plot.top()) / plot.height()).clamp(0.0, 1.0);
            mesh.colored_vertex(pos2(x, y), tint.gamma_multiply(0.75 - 0.5 * depth));
            mesh.colored_vertex(pos2(x, plot.bottom()), tint.gamma_multiply(0.03));
            if i > 0 {
                let k = (i * 2) as u32;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(Shape::mesh(mesh));

        let pts = |v: &[f32]| -> Vec<Pos2> {
            xs.iter().zip(v).map(|(&x, &d)| pos2(x, y_of(d))).collect()
        };
        let line = pts(&self.smooth);
        for (w, a) in [(10.0, 0.05), (6.0, 0.09), (3.0, 0.22)] {
            painter.line(
                line.clone(),
                Stroke::new(w, tint.gamma_multiply(a * st.glow).additive()),
            );
        }
        painter.line(line, Stroke::new(1.4, mix(tint, st.hot, 0.8)));

        painter.line(
            pts(&self.peak),
            Stroke::new(1.0, Color32::from_white_alpha(40)),
        );
        painter.extend(Shape::dashed_line(
            &pts(&self.design),
            Stroke::new(1.2, Color32::from_white_alpha(150)),
            6.0,
            4.0,
        ));

        painter.text(
            pos2(plot.right() - 4.0, plot.top() + 4.0),
            Align2::RIGHT_TOP,
            scene.title,
            FontId::proportional(15.0),
            Color32::from_gray(215),
        );
        if plot.width() >= LEGEND_MIN_WIDTH {
            painter.text(
                pos2(plot.right() - 4.0, plot.top() + 24.0),
                Align2::RIGHT_TOP,
                "glow: measured · faint: peaks · dashed: designed",
                font.clone(),
                label,
            );
        }
        painter.text(
            pos2(rect.left() + 8.0, plot.bottom() + 4.0),
            Align2::LEFT_TOP,
            "dB/Hz",
            font,
            label,
        );
    }
}
