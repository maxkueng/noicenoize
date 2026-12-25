//! Filter sections and their coefficient formulas.

use std::f64::consts::PI;

#[derive(Clone, Copy, Default)]
pub(crate) struct FirstOrder {
    pub(crate) b0: f64,
    pub(crate) b1: f64,
    pub(crate) a1: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct Trig {
    pub(crate) c1: f64,
    pub(crate) s1: f64,
    pub(crate) c2: f64,
    pub(crate) s2: f64,
}

impl Trig {
    pub(crate) fn new(w: f64) -> Self {
        let (s1, c1) = w.sin_cos();
        Self {
            c1,
            s1,
            c2: 2.0 * c1 * c1 - 1.0,
            s2: 2.0 * s1 * c1,
        }
    }
}

impl FirstOrder {
    pub(crate) fn power(&self, t: Trig) -> f64 {
        let (s, c) = (t.s1, t.c1);
        let nr = self.b0 + self.b1 * c;
        let ni = -self.b1 * s;
        let dr = 1.0 + self.a1 * c;
        let di = -self.a1 * s;
        (nr * nr + ni * ni) / (dr * dr + di * di)
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Biquad {
    pub(crate) b0: f64,
    pub(crate) b1: f64,
    pub(crate) b2: f64,
    pub(crate) a1: f64,
    pub(crate) a2: f64,
}

impl Biquad {
    pub(crate) fn norm(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    pub(crate) fn lowpass(fs: f64, f: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * clamp_hz(f, fs) / fs;
        let (s, c) = w0.sin_cos();
        let al = s / (2.0 * q);
        Self::norm(
            (1.0 - c) / 2.0,
            1.0 - c,
            (1.0 - c) / 2.0,
            1.0 + al,
            -2.0 * c,
            1.0 - al,
        )
    }

    pub(crate) fn highpass(fs: f64, f: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * clamp_hz(f, fs) / fs;
        let (s, c) = w0.sin_cos();
        let al = s / (2.0 * q);
        Self::norm(
            (1.0 + c) / 2.0,
            -(1.0 + c),
            (1.0 + c) / 2.0,
            1.0 + al,
            -2.0 * c,
            1.0 - al,
        )
    }

    pub(crate) fn lowpass1(fs: f64, f: f64) -> Self {
        let k = (PI * clamp_hz(f, fs) / fs).tan();
        let b = k / (1.0 + k);
        Self {
            b0: b,
            b1: b,
            b2: 0.0,
            a1: (k - 1.0) / (k + 1.0),
            a2: 0.0,
        }
    }

    pub(crate) fn highpass1(fs: f64, f: f64) -> Self {
        let k = (PI * clamp_hz(f, fs) / fs).tan();
        let b = 1.0 / (1.0 + k);
        Self {
            b0: b,
            b1: -b,
            b2: 0.0,
            a1: (k - 1.0) / (k + 1.0),
            a2: 0.0,
        }
    }

    pub(crate) fn peaking(fs: f64, f: f64, q: f64, db: f64) -> Self {
        let a = 10f64.powf(db / 40.0);
        let w0 = 2.0 * PI * clamp_hz(f, fs) / fs;
        let (s, c) = w0.sin_cos();
        let al = s / (2.0 * q);
        Self::norm(
            1.0 + al * a,
            -2.0 * c,
            1.0 - al * a,
            1.0 + al / a,
            -2.0 * c,
            1.0 - al / a,
        )
    }

    pub(crate) fn shelf(fs: f64, f: f64, db: f64, high: bool) -> Self {
        let a = 10f64.powf(db / 40.0);
        let w0 = 2.0 * PI * clamp_hz(f, fs) / fs;
        let (s, c) = w0.sin_cos();
        let sa = 2.0 * a.sqrt() * (s / 2.0 * 2f64.sqrt());
        let (ap, am) = (a + 1.0, a - 1.0);
        if high {
            Self::norm(
                a * (ap + am * c + sa),
                -2.0 * a * (am + ap * c),
                a * (ap + am * c - sa),
                ap - am * c + sa,
                2.0 * (am - ap * c),
                ap - am * c - sa,
            )
        } else {
            Self::norm(
                a * (ap - am * c + sa),
                2.0 * a * (am - ap * c),
                a * (ap - am * c - sa),
                ap + am * c + sa,
                -2.0 * (am + ap * c),
                ap + am * c - sa,
            )
        }
    }

    pub(crate) fn power(&self, t: Trig) -> f64 {
        let Trig { c1, s1, c2, s2 } = t;
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        (nr * nr + ni * ni) / (dr * dr + di * di)
    }
}

pub(crate) fn clamp_hz(f: f64, fs: f64) -> f64 {
    f.clamp(1.0, 0.45 * fs)
}

pub(crate) fn butterworth(fs: f64, f: f64, order: u8, high: bool, out: &mut [Biquad; 4]) -> usize {
    if order <= 1 {
        out[0] = if high {
            Biquad::highpass1(fs, f)
        } else {
            Biquad::lowpass1(fs, f)
        };
        return 1;
    }
    let n = (order as usize).min(8);
    let pairs = n / 2;
    for (k, slot) in out.iter_mut().take(pairs).enumerate() {
        let q = 1.0 / (2.0 * (PI * (2 * k + 1) as f64 / (2 * n) as f64).sin());
        *slot = if high {
            Biquad::highpass(fs, f, q)
        } else {
            Biquad::lowpass(fs, f, q)
        };
    }
    pairs
}

#[derive(Clone, Copy, Default)]
pub(crate) struct BqState {
    pub(crate) z1: f64,
    pub(crate) z2: f64,
}

impl BqState {
    pub(crate) const ZERO: Self = Self { z1: 0.0, z2: 0.0 };
}

#[inline]
pub(crate) fn run_biquad(b: &Biquad, s: &mut BqState, x: f64) -> f64 {
    let y = b.b0 * x + s.z1;
    s.z1 = b.b1 * x - b.a1 * y + s.z2;
    s.z2 = b.b2 * x - b.a2 * y;
    y
}
