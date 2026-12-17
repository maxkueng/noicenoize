//! The stereo field: levels, correlation, and a fading cloud of where the
//! sound sits between the ears.

use crate::audio::SCOPE_LEN;

/// Frames at the end of the scope that the meters and the cloud look at.
const LEVEL_N: usize = 4096;
const GONIO_N: usize = 4096;
/// The cloud is a `CLOUD` × `CLOUD` density map covering ±`CLOUD_SPAN`.
pub const CLOUD: usize = 96;
pub const CLOUD_SPAN: f32 = 1.15;
const CLOUD_FADE_SECS: f64 = 0.9;

pub struct StereoField {
    /// Smoothed RMS per ear.
    level: [f32; 2],
    /// Smoothed correlation between the ears: +1 mono, 0 fully wide.
    corr: f32,
    /// Automatic zoom that keeps the cloud filling its circle.
    gain: f32,
    cloud: Vec<f32>,
    cloud_peak: f32,
}

impl Default for StereoField {
    fn default() -> Self {
        Self::new()
    }
}

impl StereoField {
    pub fn new() -> Self {
        Self {
            level: [0.0; 2],
            corr: 0.0,
            gain: 1.0,
            cloud: vec![0.0; CLOUD * CLOUD],
            cloud_peak: 1e-6,
        }
    }

    /// Sound is still coming out.
    pub fn active(&self) -> bool {
        self.level[0] > 1e-5
    }

    /// Measures `left` and `right`, the last [`SCOPE_LEN`] frames of output.
    pub fn analyse(&mut self, left: &[f32], right: &[f32], dt: f64) {
        let tail = SCOPE_LEN - LEVEL_N;
        let (mut sl, mut sr, mut slr) = (0.0f32, 0.0f32, 0.0f32);
        for (&a, &b) in left[tail..].iter().zip(&right[tail..]) {
            sl += a * a;
            sr += b * b;
            slr += a * b;
        }
        let k = 1.0 - (-dt / 0.15).exp() as f32;
        self.level[0] += ((sl / LEVEL_N as f32).sqrt() - self.level[0]) * k;
        self.level[1] += ((sr / LEVEL_N as f32).sqrt() - self.level[1]) * k;
        let c = if sl > 1e-12 && sr > 1e-12 {
            slr / (sl * sr).sqrt()
        } else {
            0.0
        };
        self.corr += (c - self.corr) * k;
        let rms = ((sl + sr) / (2 * LEVEL_N) as f32).sqrt();
        if rms > 1e-6 {
            let kg = 1.0 - (-dt / 1.5).exp() as f32;
            self.gain += (0.33 / rms - self.gain) * kg;
        }
        self.splat_cloud(left, right, dt);
    }

    fn splat_cloud(&mut self, left: &[f32], right: &[f32], dt: f64) {
        let fade = (-dt / CLOUD_FADE_SECS).exp() as f32;
        for v in &mut self.cloud {
            *v *= fade;
        }
        let w = dt as f32;
        let scale = CLOUD as f32 / (2.0 * CLOUD_SPAN);
        let start = SCOPE_LEN - GONIO_N;
        for i in (start..SCOPE_LEN).step_by(2) {
            let (l, r) = (left[i], right[i]);
            let side = (r - l) * std::f32::consts::FRAC_1_SQRT_2 * self.gain;
            let mid = (l + r) * std::f32::consts::FRAC_1_SQRT_2 * self.gain;
            let x = (side + CLOUD_SPAN) * scale - 0.5;
            let y = (CLOUD_SPAN - mid) * scale - 0.5;
            if !(x >= 0.0 && y >= 0.0 && x < (CLOUD - 1) as f32 && y < (CLOUD - 1) as f32) {
                continue;
            }
            let (x0, y0) = (x as usize, y as usize);
            let (fx, fy) = (x - x0 as f32, y - y0 as f32);
            let k = y0 * CLOUD + x0;
            self.cloud[k] += w * (1.0 - fx) * (1.0 - fy);
            self.cloud[k + 1] += w * fx * (1.0 - fy);
            self.cloud[k + CLOUD] += w * (1.0 - fx) * fy;
            self.cloud[k + CLOUD + 1] += w * fx * fy;
        }
    }

    /// Smoothed RMS of the left and right ear.
    pub fn level(&self) -> [f32; 2] {
        self.level
    }

    /// Smoothed correlation between the ears: +1 mono, 0 fully wide.
    pub fn correlation(&self) -> f32 {
        self.corr
    }

    /// The cloud as a [`CLOUD`] × [`CLOUD`] image of brightness from 0 to 1,
    /// blurred, and faded out towards the edge of its circle.
    pub fn cloud_image(&mut self) -> Vec<f32> {
        let n = CLOUD;
        let mut blurred = vec![0.0f32; n * n];
        let mut tmp = vec![0.0f32; n * n];
        for y in 0..n {
            for x in 0..n {
                let mut acc = 0.0;
                for d in -2i32..=2 {
                    let xx = (x as i32 + d).clamp(0, n as i32 - 1) as usize;
                    acc += self.cloud[y * n + xx] * [1.0, 4.0, 6.0, 4.0, 1.0][(d + 2) as usize];
                }
                tmp[y * n + x] = acc / 16.0;
            }
        }
        let mut peak = 0.0f32;
        for y in 0..n {
            for x in 0..n {
                let mut acc = 0.0;
                for d in -2i32..=2 {
                    let yy = (y as i32 + d).clamp(0, n as i32 - 1) as usize;
                    acc += tmp[yy * n + x] * [1.0, 4.0, 6.0, 4.0, 1.0][(d + 2) as usize];
                }
                let v = acc / 16.0;
                blurred[y * n + x] = v;
                peak = peak.max(v);
            }
        }
        self.cloud_peak += (peak.max(1e-6) - self.cloud_peak) * 0.05;

        let mid = (n as f32 - 1.0) / 2.0;
        for (i, v) in blurred.iter_mut().enumerate() {
            let (x, y) = ((i % n) as f32 - mid, (i / n) as f32 - mid);
            let edge =
                (1.0 - ((x * x + y * y).sqrt() / mid - 0.85).max(0.0) / 0.15).clamp(0.0, 1.0);
            *v = (*v / self.cloud_peak).clamp(0.0, 1.0).powf(0.55) * edge;
        }
        blurred
    }
}
