//! The visuals: draws what `noicenoize_core::analysis` measures.

mod landscape;
mod spectrum;
mod stereo;
mod style;
mod waterfall;

pub use style::{Style, noise_tint, rgb};

use eframe::egui::{self, Rect, Sense, pos2, vec2};
use noicenoize_core::analysis::{Analyzer, F_MIN};
use noicenoize_core::audio::Shared;
use noicenoize_core::look::History;
use noicenoize_dsp::Params;
use stereo::StereoView;
use waterfall::WaterfallView;

/// Space between the visuals.
const GAP: f32 = 8.0;

/// What a frame is painted with.
struct Scene<'a> {
    style: Style,
    title: &'a str,
    /// A line under the title. Without one, the spectrum explains its lines there.
    caption: Option<&'a str>,
    f_max: f64,
}

/// Where frequency `f` sits horizontally in `plot`.
fn freq_x(plot: Rect, f: f64, f_max: f64) -> f32 {
    plot.left() + plot.width() * ((f / F_MIN).ln() / (f_max / F_MIN).ln()) as f32
}

#[derive(Default)]
pub struct Viz {
    analyzer: Analyzer,
    waterfall: WaterfallView,
    stereo: StereoView,
    /// The landscape was painted last, and had hills on their way.
    landscape_moving: bool,
}

impl Viz {
    /// Something is still moving, so frames should keep coming.
    pub fn active(&self) -> bool {
        self.analyzer.active() || self.landscape_moving
    }

    /// Takes in the latest output. `params` and `fs` are what is playing.
    pub fn update(&mut self, shared: &Shared, params: &Params, fs: f64) {
        self.analyzer.update(shared, params, fs);
    }

    /// The same from sound rendered ahead of time: `left` and `right` are
    /// what came since the last call, `dt` seconds of it.
    pub fn feed(&mut self, left: &[f32], right: &[f32], params: &Params, fs: f64, dt: f64) {
        self.analyzer.feed(left, right, params, fs, dt);
    }

    /// For a frame that was fed but is not painted: what adapts a little
    /// with every painted frame adapts here too.
    pub fn skip_frame(&mut self) {
        self.analyzer.stereo.cloud_image();
    }

    /// Paints into all the space `ui` has left: spectrum above its history
    /// (waterfall or landscape) on the left, stereo field down the right.
    pub fn show(&mut self, ui: &mut egui::Ui, style: Style, title: &str, caption: Option<&str>) {
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let scene = Scene {
            style,
            title,
            caption,
            f_max: self.analyzer.f_max(),
        };
        let side = (rect.width() * 0.28).clamp(200.0, 320.0);
        let left = Rect::from_min_max(rect.min, pos2(rect.right() - side - GAP, rect.bottom()));
        let stereo = Rect::from_min_max(pos2(rect.right() - side, rect.top()), rect.max);
        let spectrum_h = (left.height() * 0.56).round();
        let spectrum = Rect::from_min_size(left.min, vec2(left.width(), spectrum_h));
        let waterfall = Rect::from_min_max(pos2(left.left(), spectrum.bottom() + GAP), left.max);

        // The spectrum and the waterfall share a frequency axis.
        let plot_x = (spectrum.left() + 44.0, spectrum.right() - 12.0);
        let analyzer = &mut self.analyzer;
        spectrum::paint(&analyzer.spectrum, ui, spectrum, plot_x, &scene);
        self.landscape_moving = false;
        match style.history {
            History::Waterfall => {
                self.waterfall
                    .paint(&analyzer.waterfall, ui, waterfall, plot_x, &scene)
            }
            History::Landscape => {
                self.landscape_moving =
                    landscape::paint(&analyzer.waterfall, ui, waterfall, &scene);
            }
        }
        self.stereo.paint(&mut analyzer.stereo, ui, stereo, style);
    }
}
