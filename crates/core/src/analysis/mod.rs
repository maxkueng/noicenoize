//! What the visuals show, measured from the sound that is playing. Drawing
//! it is up to each platform's interface.

mod scale;
pub mod spectrum;
pub mod stereo;
pub mod waterfall;

pub use scale::{DB_BOTTOM, DB_TOP, F_MIN, FREQ_TICKS, POINTS, f_max, freq_at};
pub use spectrum::Spectrum;
pub use stereo::StereoField;
pub use waterfall::Waterfall;

use crate::audio::{SCOPE_LEN, Shared};
use noicenoize_dsp::Params;
use std::time::Instant;

/// Call [`Analyzer::update`] once per frame, then read the parts.
pub struct Analyzer {
    left: Vec<f32>,
    right: Vec<f32>,
    pub spectrum: Spectrum,
    pub waterfall: Waterfall,
    pub stereo: StereoField,
    f_max: f64,
    last_update: Option<Instant>,
}

impl Default for Analyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer {
    pub fn new() -> Self {
        Self {
            left: vec![0.0; SCOPE_LEN],
            right: vec![0.0; SCOPE_LEN],
            spectrum: Spectrum::new(),
            waterfall: Waterfall::new(),
            stereo: StereoField::new(),
            f_max: f_max(48000.0),
            last_update: None,
        }
    }

    /// Something is still moving, so frames should keep coming.
    pub fn active(&self) -> bool {
        self.spectrum.active() || self.stereo.active()
    }

    /// The highest frequency on the axis.
    pub fn f_max(&self) -> f64 {
        self.f_max
    }

    /// Takes in the latest output. `params` and `fs` are what is playing.
    pub fn update(&mut self, shared: &Shared, params: &Params, fs: f64) {
        let now = Instant::now();
        let dt = self
            .last_update
            .map_or(0.016, |t| (now - t).as_secs_f64())
            .clamp(0.0, 0.25);
        self.last_update = Some(now);
        self.f_max = f_max(fs);

        shared.snapshot(&mut self.left, &mut self.right);
        self.spectrum.analyse(&self.left, fs, self.f_max, dt);
        self.spectrum.set_design(params, fs, self.f_max);
        self.waterfall.push(self.spectrum.now(), dt);
        self.stereo.analyse(&self.left, &self.right, dt);
    }
}
