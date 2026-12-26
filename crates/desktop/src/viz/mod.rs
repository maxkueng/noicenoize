//! The visuals: draws what `noicenoize_core::analysis` measures.

mod landscape;
mod spectrum;
mod stereo;
mod style;
mod title;
mod waterfall;

pub use style::{Style, noise_tint, rgb};

use eframe::egui::{self, Rect, Sense, pos2, vec2};
use noicenoize_core::analysis::{Analyzer, F_MIN};
use noicenoize_core::audio::Shared;
use noicenoize_core::look::Visual;
use noicenoize_dsp::Params;
use stereo::StereoView;
use waterfall::WaterfallView;

/// Space between the visuals.
const GAP: f32 = 8.0;

/// What a frame is painted with.
struct Scene<'a> {
    style: Style,
    title: &'a str,
    /// A line under the title. Without one, a spectrum on top explains its
    /// lines there.
    caption: Option<&'a str>,
    f_max: f64,
}

/// Where frequency `f` sits horizontally in `plot`.
fn freq_x(plot: Rect, f: f64, f_max: f64) -> f32 {
    plot.left() + plot.width() * ((f / F_MIN).ln() / (f_max / F_MIN).ln()) as f32
}

/// One of the two panels beside the stereo field.
struct Panel {
    visual: Visual,
    rect: Rect,
    /// What the other one shows.
    other: Visual,
    /// The top of it, in points, that the title takes.
    titled: f32,
}

#[derive(Default)]
pub struct Viz {
    analyzer: Analyzer,
    waterfall: WaterfallView,
    stereo: StereoView,
    /// A landscape was painted last, and had hills on their way.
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

    /// Paints into all the space `ui` has left: on the left the two panels
    /// the style chooses, the larger on top, and the stereo field down the
    /// right.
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
        let upper_h = (left.height() * 0.56).round();
        let upper = Rect::from_min_size(left.min, vec2(left.width(), upper_h));
        let lower = Rect::from_min_max(pos2(left.left(), upper.bottom() + GAP), left.max);

        self.landscape_moving = false;
        // Whatever has a frequency axis shares it with the other panel.
        let plot_x = (left.left() + 44.0, left.right() - 12.0);
        let titled = title::height(&scene);
        let above = Panel {
            visual: style.upper,
            rect: upper,
            other: style.lower,
            titled,
        };
        let below = Panel {
            visual: style.lower,
            rect: lower,
            other: style.upper,
            titled: 0.0,
        };
        self.panel(ui, above, plot_x, &scene);
        self.panel(ui, below, plot_x, &scene);
        let spectrum = style.upper == Visual::Spectrum;
        title::paint(ui, upper, &scene, spectrum, !spectrum);
        self.stereo
            .paint(&mut self.analyzer.stereo, ui, stereo, style);
    }

    /// Paints one of the two panels.
    fn panel(&mut self, ui: &egui::Ui, panel: Panel, plot_x: (f32, f32), scene: &Scene) {
        let Panel {
            visual,
            rect,
            other,
            titled,
        } = panel;
        let analyzer = &self.analyzer;
        match visual {
            Visual::Spectrum => spectrum::paint(&analyzer.spectrum, ui, rect, plot_x, scene),
            Visual::Waterfall => {
                // A spectrum beside it has the frequencies written on it.
                let axis = other != Visual::Spectrum;
                self.waterfall
                    .paint(&analyzer.waterfall, ui, rect, plot_x, scene, axis);
            }
            Visual::Landscape => {
                self.landscape_moving |=
                    landscape::paint(&analyzer.waterfall, ui, rect, scene, titled);
            }
        }
    }
}
