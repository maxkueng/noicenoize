//! The visuals: what is coming out of the speakers, as it happens.

mod scale;
mod spectrum;
mod stereo;
mod style;
mod waterfall;

pub use style::{Look, PALETTES, Style, noise_tint, rgb};

use crate::audio::{SCOPE_LEN, Shared};
use eframe::egui::{self, Rect, Sense, pos2, vec2};
use noicenoize_dsp::Params;
use spectrum::Spectrum;
use std::time::Instant;
use stereo::StereoField;
use waterfall::Waterfall;

/// Space between the visuals.
const GAP: f32 = 8.0;
/// Narrower than this, the visuals are stacked instead of side by side.
const STACK_BELOW_WIDTH: f32 = 560.0;
/// Stacked and shorter than this, only the spectrum is shown.
const SPECTRUM_ONLY_BELOW_HEIGHT: f32 = 380.0;

/// What a frame is painted with.
struct Scene<'a> {
    style: Style,
    title: &'a str,
    f_max: f64,
}

pub struct Viz {
    left: Vec<f32>,
    right: Vec<f32>,
    spectrum: Spectrum,
    waterfall: Waterfall,
    stereo: StereoField,
    f_max: f64,
    last_update: Option<Instant>,
}

impl Default for Viz {
    fn default() -> Self {
        Self::new()
    }
}

impl Viz {
    pub fn new() -> Self {
        Self {
            left: vec![0.0; SCOPE_LEN],
            right: vec![0.0; SCOPE_LEN],
            spectrum: Spectrum::new(),
            waterfall: Waterfall::new(),
            stereo: StereoField::new(),
            f_max: scale::f_max(48000.0),
            last_update: None,
        }
    }

    /// Something is still moving, so frames should keep coming.
    pub fn active(&self) -> bool {
        self.spectrum.active() || self.stereo.active()
    }

    /// Takes in the latest output. `params` and `fs` are what is playing.
    pub fn update(&mut self, shared: &Shared, params: &Params, fs: f64) {
        let now = Instant::now();
        let dt = self
            .last_update
            .map_or(0.016, |t| (now - t).as_secs_f64())
            .clamp(0.0, 0.25);
        self.last_update = Some(now);
        self.f_max = scale::f_max(fs);

        shared.snapshot(&mut self.left, &mut self.right);
        self.spectrum.analyse(&self.left, fs, self.f_max, dt);
        self.spectrum.set_design(params, fs, self.f_max);
        self.waterfall.push(self.spectrum.now(), dt);
        self.stereo.analyse(&self.left, &self.right, dt);
    }

    /// Paints into all the space `ui` has left.
    pub fn show(&mut self, ui: &mut egui::Ui, style: Style, title: &str) {
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let scene = Scene {
            style,
            title,
            f_max: self.f_max,
        };
        let (spectrum, rest) = if rect.width() >= STACK_BELOW_WIDTH {
            side_by_side(rect)
        } else if rect.height() >= SPECTRUM_ONLY_BELOW_HEIGHT {
            stacked(rect)
        } else {
            (rect, None)
        };

        // The spectrum and the waterfall share a frequency axis.
        let plot_x = (spectrum.left() + 44.0, spectrum.right() - 12.0);
        self.spectrum.paint(ui, spectrum, plot_x, &scene);
        if let Some((waterfall, stereo)) = rest {
            self.waterfall.paint(ui, waterfall, plot_x, &scene);
            self.stereo.paint(ui, stereo, style);
        }
    }
}

/// Spectrum above waterfall on the left, stereo field down the right.
fn side_by_side(rect: Rect) -> (Rect, Option<(Rect, Rect)>) {
    let side = (rect.width() * 0.28).clamp(200.0, 320.0);
    let left = Rect::from_min_max(rect.min, pos2(rect.right() - side - GAP, rect.bottom()));
    let stereo = Rect::from_min_max(pos2(rect.right() - side, rect.top()), rect.max);
    let spectrum_h = (left.height() * 0.56).round();
    let spectrum = Rect::from_min_size(left.min, vec2(left.width(), spectrum_h));
    let waterfall = Rect::from_min_max(pos2(left.left(), spectrum.bottom() + GAP), left.max);
    (spectrum, Some((waterfall, stereo)))
}

/// Spectrum, waterfall and stereo field from top to bottom.
fn stacked(rect: Rect) -> (Rect, Option<(Rect, Rect)>) {
    let spectrum_h = (rect.height() * 0.34).round();
    let waterfall_h = (rect.height() * 0.26).round();
    let spectrum = Rect::from_min_size(rect.min, vec2(rect.width(), spectrum_h));
    let waterfall = Rect::from_min_size(
        pos2(rect.left(), spectrum.bottom() + GAP),
        vec2(rect.width(), waterfall_h),
    );
    let stereo = Rect::from_min_max(pos2(rect.left(), waterfall.bottom() + GAP), rect.max);
    (spectrum, Some((waterfall, stereo)))
}
