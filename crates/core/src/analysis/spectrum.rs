//! The measured spectrum, and the one the settings are designed to give.

use super::scale::{DB_BOTTOM, F_MIN, POINTS, freq_at};
use crate::audio::SCOPE_LEN;
use noicenoize_dsp::{Design, Params, db_to_gain};
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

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

impl Default for Spectrum {
    fn default() -> Self {
        Self::new()
    }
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

    /// Smoothed over about a fifth of a second.
    pub fn smooth(&self) -> &[f32] {
        &self.smooth
    }

    /// The highest recent values, slowly falling.
    pub fn peak(&self) -> &[f32] {
        &self.peak
    }

    /// What the current settings should produce.
    pub fn design(&self) -> &[f32] {
        &self.design
    }
}
