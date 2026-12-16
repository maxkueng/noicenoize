//! Turns [`Params`] into filter coefficients and predicts the result.

use crate::filter::{Biquad, FirstOrder, Trig, butterworth};
use crate::params::Params;
use std::f64::consts::PI;

/// RMS level every sound is normalised to, before volume.
pub const TARGET_RMS: f64 = 0.1;
pub(crate) const MAX_COLOR: usize = 96;

/// Static part of the signal chain: color tilt, HP, LP, EQ, and the gain that
/// brings the whole thing to TARGET_RMS for unit-variance white input.
#[derive(Clone)]
pub struct Design {
    pub(crate) fs: f64,
    pub(crate) color: [FirstOrder; MAX_COLOR],
    pub(crate) n_color: usize,
    pub(crate) hp: [Biquad; 4],
    pub(crate) n_hp: usize,
    pub(crate) lp: [Biquad; 4],
    pub(crate) n_lp: usize,
    pub(crate) eq: [Biquad; 3],
    pub(crate) n_eq: usize,
    pub norm: f64,
}

impl Design {
    pub fn new(p: &Params, fs: f64) -> Self {
        let mut d = Self {
            fs,
            color: [FirstOrder::default(); MAX_COLOR],
            n_color: 0,
            hp: [Biquad::default(); 4],
            n_hp: 0,
            lp: [Biquad::default(); 4],
            n_lp: 0,
            eq: [Biquad::default(); 3],
            n_eq: 0,
            norm: 1.0,
        };
        d.build_color(p.color, p.color_floor_hz);
        if p.hp_on {
            d.n_hp = butterworth(fs, p.hp_hz, p.hp_order, true, &mut d.hp);
        }
        if p.lp_on {
            d.n_lp = butterworth(fs, p.lp_hz, p.lp_order, false, &mut d.lp);
        }
        if p.low_shelf_db.abs() > 0.01 {
            d.eq[d.n_eq] = Biquad::shelf(fs, p.low_shelf_hz, p.low_shelf_db, false);
            d.n_eq += 1;
        }
        if p.mid_db.abs() > 0.01 {
            d.eq[d.n_eq] = Biquad::peaking(fs, p.mid_hz, p.mid_q.max(0.1), p.mid_db);
            d.n_eq += 1;
        }
        if p.high_shelf_db.abs() > 0.01 {
            d.eq[d.n_eq] = Biquad::shelf(fs, p.high_shelf_hz, p.high_shelf_db, true);
            d.n_eq += 1;
        }
        d.norm = TARGET_RMS / d.mean_power().sqrt().max(1e-30);
        d
    }

    /// 1/f^alpha power spectrum approximated by interleaved real poles and zeros
    /// spaced every half octave. Between a pole and its zero the slope is
    /// -6 dB/oct, so the average slope is set by where the zero sits.
    fn build_color(&mut self, alpha: f64, floor_hz: f64) {
        let alpha = alpha.clamp(-2.0, 4.0);
        let mut segments = [0.0f64; 2];
        if alpha > 0.0 {
            segments[0] = alpha.min(2.0);
            segments[1] = alpha - segments[0];
        } else {
            segments[0] = alpha;
        }
        let step = 0.5;
        let top = (0.45 * self.fs).min(22000.0);
        let floor = floor_hz.clamp(1.0, 200.0);
        for &a in &segments {
            if a.abs() < 1e-6 {
                continue;
            }
            let mut f = floor;
            while f <= top && self.n_color < MAX_COLOR {
                let other = f * 2f64.powf(step * a.abs() / 2.0);
                let (pole, zero) = if a > 0.0 {
                    (Some(f), Some(other))
                } else {
                    (Some(other), Some(f))
                };
                let pole = pole.filter(|&x| x <= 0.45 * self.fs);
                let zero = zero.filter(|&x| x <= 0.45 * self.fs);
                self.color[self.n_color] = self.first_order(zero, pole);
                self.n_color += 1;
                f *= 2f64.powf(step);
            }
        }
    }

    fn first_order(&self, zero: Option<f64>, pole: Option<f64>) -> FirstOrder {
        let k = 2.0 * self.fs;
        let warp = |f: f64| k * (PI * f / self.fs).tan();
        let (n0, n1) = match zero {
            Some(z) => {
                let w = warp(z);
                (k + w, w - k)
            }
            None => (k, 0.0),
        };
        let (d0, d1) = match pole {
            Some(p) => {
                let w = warp(p);
                (k + w, w - k)
            }
            None => (k, 0.0),
        };
        FirstOrder {
            b0: n0 / d0,
            b1: n1 / d0,
            a1: d1 / d0,
        }
    }

    pub fn power_at(&self, f: f64) -> f64 {
        let t = Trig::new(2.0 * PI * f / self.fs);
        let mut p = 1.0;
        for s in &self.color[..self.n_color] {
            p *= s.power(t);
        }
        for b in self.hp[..self.n_hp]
            .iter()
            .chain(&self.lp[..self.n_lp])
            .chain(&self.eq[..self.n_eq])
        {
            p *= b.power(t);
        }
        p
    }

    /// Output variance for unit-variance white input = mean of |H|^2 over [0, fs/2].
    fn mean_power(&self) -> f64 {
        let nyq = self.fs / 2.0;
        let f0 = 0.25;
        let n = 2000;
        let ratio = (nyq / f0).ln();
        let mut acc = self.power_at(f0) * f0;
        let mut prev_f = f0;
        let mut prev_p = self.power_at(f0);
        for i in 1..=n {
            let f = f0 * (ratio * i as f64 / n as f64).exp();
            let p = self.power_at(f.min(nyq * 0.9999));
            acc += 0.5 * (p + prev_p) * (f - prev_f);
            prev_f = f;
            prev_p = p;
        }
        acc / nyq
    }

    /// One-sided PSD (per Hz) of the normalized chain output, before volume.
    pub fn psd(&self, f: f64) -> f64 {
        self.norm * self.norm * self.power_at(f) * 2.0 / self.fs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_matches_alpha() {
        for alpha in [-2.0, -1.0, 1.0, 2.0, 3.0] {
            let p = Params {
                color: alpha,
                color_floor_hz: 5.0,
                lp_on: false,
                hp_on: false,
                ..Params::default()
            };
            let d = Design::new(&p, 48000.0);
            let db = |f: f64| 10.0 * d.power_at(f).log10();
            let per_oct = (db(4000.0) - db(250.0)) / 4.0;
            let want = -10.0 * 2f64.log10() * alpha;
            assert!(
                (per_oct - want).abs() < 0.3,
                "alpha {alpha}: {per_oct} dB/oct, want {want}"
            );
        }
    }

    #[test]
    fn redesign_is_cheap_enough_for_audio_thread() {
        let p = Params {
            color: 3.3,
            color_floor_hz: 1.0,
            low_shelf_db: 3.0,
            mid_db: 2.0,
            high_shelf_db: -2.0,
            ..Params::default()
        };
        let t = std::time::Instant::now();
        for _ in 0..20 {
            std::hint::black_box(Design::new(&p, 48000.0));
        }
        let per = t.elapsed() / 20;
        eprintln!("design: {per:?}");
        assert!(per < std::time::Duration::from_millis(3));
    }
}
