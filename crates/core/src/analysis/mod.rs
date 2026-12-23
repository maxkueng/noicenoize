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
        shared.snapshot(&mut self.left, &mut self.right);
        self.analyse(params, fs, dt);
    }

    /// The same without a sound device or a clock, for rendering ahead of
    /// time: `left` and `right` are the output since the last call, `dt`
    /// seconds of it.
    pub fn feed(&mut self, left: &[f32], right: &[f32], params: &Params, fs: f64, dt: f64) {
        for (scope, new) in [(&mut self.left, left), (&mut self.right, right)] {
            let new = &new[new.len().saturating_sub(SCOPE_LEN)..];
            scope.copy_within(new.len().., 0);
            scope[SCOPE_LEN - new.len()..].copy_from_slice(new);
        }
        self.analyse(params, fs, dt);
    }

    fn analyse(&mut self, params: &Params, fs: f64, dt: f64) {
        self.f_max = f_max(fs);
        self.spectrum.analyse(&self.left, fs, self.f_max, dt);
        self.spectrum.set_design(params, fs, self.f_max);
        self.waterfall.push(self.spectrum.now(), dt);
        self.stereo.analyse(&self.left, &self.right, dt);
    }
}
