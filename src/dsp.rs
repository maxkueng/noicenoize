use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const TARGET_RMS: f64 = 0.1;
const MAX_COLOR: usize = 96;
const MOD_BLOCK: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Params {
    pub color: f64,
    pub color_floor_hz: f64,
    pub hp_on: bool,
    pub hp_hz: f64,
    pub hp_order: u8,
    pub lp_on: bool,
    pub lp_hz: f64,
    pub lp_order: u8,
    pub low_shelf_db: f64,
    pub low_shelf_hz: f64,
    pub mid_db: f64,
    pub mid_hz: f64,
    pub mid_q: f64,
    pub high_shelf_db: f64,
    pub high_shelf_hz: f64,
    pub width: f64,
    pub waves_depth: f64,
    pub waves_period_s: f64,
    pub drift_octaves: f64,
    pub drift_rate_hz: f64,
    pub crackle_density: f64,
    pub crackle_level: f64,
    pub volume_db: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            color: 2.0,
            color_floor_hz: 8.0,
            hp_on: true,
            hp_hz: 18.0,
            hp_order: 2,
            lp_on: true,
            lp_hz: 140.0,
            lp_order: 4,
            low_shelf_db: 0.0,
            low_shelf_hz: 120.0,
            mid_db: 0.0,
            mid_hz: 1000.0,
            mid_q: 0.7,
            high_shelf_db: 0.0,
            high_shelf_hz: 6000.0,
            width: 1.0,
            waves_depth: 0.0,
            waves_period_s: 9.0,
            drift_octaves: 0.0,
            drift_rate_hz: 0.1,
            crackle_density: 0.0,
            crackle_level: 0.3,
            volume_db: -6.0,
        }
    }
}

impl Params {
    /// Same sound, ignoring volume. Tolerant of the float noise that slider
    /// step snapping introduces (1.7 becomes 1.7000000000000002).
    pub fn sounds_like(&self, other: &Params) -> bool {
        let (Ok(serde_json::Value::Object(a)), Ok(serde_json::Value::Object(b))) =
            (serde_json::to_value(self), serde_json::to_value(other))
        else {
            return false;
        };
        a.iter()
            .filter(|(k, _)| k.as_str() != "volume_db")
            .all(|(k, va)| match (va, &b[k]) {
                (serde_json::Value::Number(x), serde_json::Value::Number(y)) => {
                    let (x, y) = (
                        x.as_f64().unwrap_or(f64::NAN),
                        y.as_f64().unwrap_or(f64::NAN),
                    );
                    (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0)
                }
                (x, y) => x == y,
            })
    }
}

pub fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

#[derive(Clone, Copy, Default)]
struct FirstOrder {
    b0: f64,
    b1: f64,
    a1: f64,
}

#[derive(Clone, Copy)]
struct Trig {
    c1: f64,
    s1: f64,
    c2: f64,
    s2: f64,
}

impl Trig {
    fn new(w: f64) -> Self {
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
    fn power(&self, t: Trig) -> f64 {
        let (s, c) = (t.s1, t.c1);
        let nr = self.b0 + self.b1 * c;
        let ni = -self.b1 * s;
        let dr = 1.0 + self.a1 * c;
        let di = -self.a1 * s;
        (nr * nr + ni * ni) / (dr * dr + di * di)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Biquad {
    fn norm(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn lowpass(fs: f64, f: f64, q: f64) -> Self {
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

    fn highpass(fs: f64, f: f64, q: f64) -> Self {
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

    fn lowpass1(fs: f64, f: f64) -> Self {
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

    fn highpass1(fs: f64, f: f64) -> Self {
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

    fn peaking(fs: f64, f: f64, q: f64, db: f64) -> Self {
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

    fn shelf(fs: f64, f: f64, db: f64, high: bool) -> Self {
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

    fn power(&self, t: Trig) -> f64 {
        let Trig { c1, s1, c2, s2 } = t;
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        (nr * nr + ni * ni) / (dr * dr + di * di)
    }
}

fn clamp_hz(f: f64, fs: f64) -> f64 {
    f.clamp(1.0, 0.45 * fs)
}

fn butterworth(fs: f64, f: f64, order: u8, high: bool, out: &mut [Biquad; 4]) -> usize {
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

/// Static part of the signal chain: color tilt, HP, LP, EQ, and the gain that
/// brings the whole thing to TARGET_RMS for unit-variance white input.
#[derive(Clone)]
pub struct Design {
    fs: f64,
    color: [FirstOrder; MAX_COLOR],
    n_color: usize,
    hp: [Biquad; 4],
    n_hp: usize,
    lp: [Biquad; 4],
    n_lp: usize,
    eq: [Biquad; 3],
    n_eq: usize,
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

#[derive(Clone, Copy, Default)]
struct BqState {
    z1: f64,
    z2: f64,
}

#[inline]
fn run_biquad(b: &Biquad, s: &mut BqState, x: f64) -> f64 {
    let y = b.b0 * x + s.z1;
    s.z1 = b.b1 * x - b.a1 * y + s.z2;
    s.z2 = b.b2 * x - b.a2 * y;
    y
}

pub struct Rng(u64, u64, u64, u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut z = seed;
        let mut next = || {
            z = z.wrapping_add(0x9E3779B97F4A7C15);
            let mut x = z;
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
            x ^ (x >> 31)
        };
        Self(next(), next(), next(), next())
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let r = (self.0.wrapping_add(self.3))
            .rotate_left(23)
            .wrapping_add(self.0);
        let t = self.1 << 17;
        self.2 ^= self.0;
        self.3 ^= self.1;
        self.1 ^= self.2;
        self.0 ^= self.3;
        self.2 ^= t;
        self.3 = self.3.rotate_left(45);
        r
    }

    #[inline]
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Uniform, zero mean, unit variance.
    #[inline]
    pub fn white(&mut self) -> f64 {
        (self.unit() * 2.0 - 1.0) * 3f64.sqrt()
    }
}

pub fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5EED)
}

#[derive(Clone, Copy)]
struct Channel {
    color: [f64; MAX_COLOR],
    hp: [BqState; 4],
    lp: [BqState; 4],
    eq: [BqState; 3],
    crackle_env: f64,
}

pub struct Engine {
    fs: f64,
    params: Params,
    design: Design,
    lp_live: [Biquad; 4],
    n_lp_live: usize,
    ch: [Channel; 2],
    rng: [Rng; 2],
    rng_ctl: Rng,
    norm_s: f64,
    vol_s: f64,
    gate: f64,
    smooth_k: f64,
    crackle_decay: f64,
    waves_phase: f64,
    waves_period: f64,
    drift_t: f64,
    drift_prev: f64,
    drift_next: f64,
    mod_amp_prev: f64,
    mod_amp: f64,
    block_pos: usize,
}

impl Engine {
    pub fn new(params: Params, fs: f64) -> Self {
        let s = seed();
        let design = Design::new(&params, fs);
        let mut e = Self {
            fs,
            params,
            norm_s: design.norm,
            vol_s: db_to_gain(params.volume_db),
            design,
            lp_live: [Biquad::default(); 4],
            n_lp_live: 0,
            ch: [Channel {
                color: [0.0; MAX_COLOR],
                hp: [BqState::default(); 4],
                lp: [BqState::default(); 4],
                eq: [BqState::default(); 3],
                crackle_env: 0.0,
            }; 2],
            rng: [Rng::new(s), Rng::new(s ^ 0xA5A5_5A5A_DEAD_BEEF)],
            rng_ctl: Rng::new(s.rotate_left(17)),
            gate: 0.0,
            smooth_k: 1.0 - (-1.0 / (0.05 * fs)).exp(),
            crackle_decay: (-1.0 / (0.0004 * fs)).exp(),
            waves_phase: 0.0,
            waves_period: params.waves_period_s,
            drift_t: 0.0,
            drift_prev: 0.0,
            drift_next: 0.0,
            mod_amp_prev: 1.0,
            mod_amp: 1.0,
            block_pos: 0,
        };
        e.drift_next = e.rng_ctl.unit() * 2.0 - 1.0;
        e.update_modulation(0);
        e
    }

    pub fn set_params(&mut self, p: Params) {
        if p == self.params {
            return;
        }
        let redesign = design_key(&p) != design_key(&self.params);
        self.params = p;
        if redesign {
            self.design = Design::new(&p, self.fs);
        }
    }

    pub fn set_gate(&mut self, g: f64) {
        self.gate = g;
    }

    pub fn gate(&self) -> f64 {
        self.gate
    }

    /// Discard output until the low-frequency filters have settled.
    pub fn preroll(&mut self, seconds: f64) {
        let mut scratch = [0f32; 2048];
        let mut left = (seconds * self.fs) as usize;
        while left > 0 {
            let n = left.min(1024);
            self.render(&mut scratch[..n * 2], 1.0);
            left -= n;
        }
    }

    fn waves_shape(phase: f64) -> f64 {
        let crest = 0.4;
        let p = if phase < crest {
            0.5 * phase / crest
        } else {
            0.5 + 0.5 * (phase - crest) / (1.0 - crest)
        };
        (0.5 - 0.5 * (2.0 * PI * p).cos()).powf(1.3)
    }

    fn update_modulation(&mut self, frames: usize) {
        let p = &self.params;
        let dt = frames as f64 / self.fs;

        self.waves_phase += dt / self.waves_period.max(0.5);
        if self.waves_phase >= 1.0 {
            self.waves_phase -= 1.0;
            let jitter = 0.8 + 0.4 * self.rng_ctl.unit();
            self.waves_period = p.waves_period_s * jitter;
        }
        let w = Self::waves_shape(self.waves_phase);
        let depth = p.waves_depth.clamp(0.0, 1.0);

        self.drift_t += dt * p.drift_rate_hz.max(0.001);
        while self.drift_t >= 1.0 {
            self.drift_t -= 1.0;
            self.drift_prev = self.drift_next;
            self.drift_next = self.rng_ctl.unit() * 2.0 - 1.0;
        }
        let e = 0.5 - 0.5 * (PI * self.drift_t).cos();
        let drift = self.drift_prev + (self.drift_next - self.drift_prev) * e;

        self.mod_amp_prev = self.mod_amp;
        self.mod_amp = 1.0 - depth * 0.85 * (1.0 - w);

        if p.lp_on {
            let mult = 2f64.powf(depth * 1.5 * (w - 0.5) + p.drift_octaves * drift);
            self.n_lp_live = butterworth(
                self.fs,
                p.lp_hz * mult,
                p.lp_order,
                false,
                &mut self.lp_live,
            );
        } else {
            self.n_lp_live = 0;
        }
    }

    #[inline]
    fn filter(&mut self, c: usize, x: f64) -> f64 {
        let d = &self.design;
        let st = &mut self.ch[c];
        let mut y = x;
        for i in 0..d.n_color {
            let s = &d.color[i];
            let out = s.b0 * y + st.color[i];
            st.color[i] = s.b1 * y - s.a1 * out;
            y = out;
        }
        for i in 0..d.n_hp {
            y = run_biquad(&d.hp[i], &mut st.hp[i], y);
        }
        for i in 0..self.n_lp_live {
            y = run_biquad(&self.lp_live[i], &mut st.lp[i], y);
        }
        for i in 0..d.n_eq {
            y = run_biquad(&d.eq[i], &mut st.eq[i], y);
        }
        y
    }

    /// Fills an interleaved stereo buffer. `gate_target` is 0..1 (play/stop/sleep fade).
    pub fn render(&mut self, out: &mut [f32], gate_target: f64) {
        let gate_step = 1.0 / (0.4 * self.fs);
        let crackle_p = self.params.crackle_density.max(0.0) / self.fs;
        let crackle_lvl = self.params.crackle_level.clamp(0.0, 1.0) * 0.6;
        let w = self.params.width.clamp(0.0, 1.0);
        let width_g = (2.0 / (1.0 + w * w)).sqrt();
        let vol_target = db_to_gain(self.params.volume_db);

        for frame in out.as_chunks_mut::<2>().0 {
            if self.block_pos == 0 {
                self.update_modulation(MOD_BLOCK);
            }
            let interp = self.block_pos as f64 / MOD_BLOCK as f64;
            let amp_mod = self.mod_amp_prev + (self.mod_amp - self.mod_amp_prev) * interp;
            self.block_pos = (self.block_pos + 1) % MOD_BLOCK;

            self.norm_s += (self.design.norm - self.norm_s) * self.smooth_k;
            self.vol_s += (vol_target - self.vol_s) * self.smooth_k;
            if self.gate < gate_target {
                self.gate = (self.gate + gate_step).min(gate_target);
            } else if self.gate > gate_target {
                self.gate = (self.gate - gate_step).max(gate_target);
            }

            let xl = self.rng[0].white();
            let xr = self.rng[1].white();
            let l = self.filter(0, xl);
            let r = self.filter(1, xr);
            let m = 0.5 * (l + r);
            let s = 0.5 * (l - r) * w;
            let mut yl = (m + s) * width_g * self.norm_s * amp_mod;
            let mut yr = (m - s) * width_g * self.norm_s * amp_mod;

            if crackle_lvl > 0.0 && crackle_p > 0.0 {
                if self.rng_ctl.unit() < crackle_p {
                    let u = self.rng_ctl.unit();
                    let amp = crackle_lvl * (0.05 + 0.95 * u * u * u);
                    let pan = self.rng_ctl.unit() * 0.5 * PI;
                    self.ch[0].crackle_env += amp * pan.cos();
                    self.ch[1].crackle_env += amp * pan.sin();
                }
                yl += self.ch[0].crackle_env * self.rng[0].white();
                yr += self.ch[1].crackle_env * self.rng[1].white();
            }
            self.ch[0].crackle_env *= self.crackle_decay;
            self.ch[1].crackle_env *= self.crackle_decay;

            let g = self.vol_s * self.gate * self.gate;
            frame[0] = soft_clip(yl * g) as f32;
            frame[1] = soft_clip(yr * g) as f32;
        }
    }
}

fn design_key(p: &Params) -> Params {
    Params {
        width: 0.0,
        waves_depth: 0.0,
        waves_period_s: 0.0,
        drift_octaves: 0.0,
        drift_rate_hz: 0.0,
        crackle_density: 0.0,
        crackle_level: 0.0,
        volume_db: 0.0,
        ..*p
    }
}

#[inline]
fn soft_clip(x: f64) -> f64 {
    const T: f64 = 0.85;
    let a = x.abs();
    if a <= T {
        x
    } else {
        x.signum() * (T + (1.0 - T) * ((a - T) / (1.0 - T)).tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_matching_survives_slider_snapping() {
        let p = Params {
            color: 1.7,
            ..Params::default()
        };
        let snapped = Params {
            color: 1.7000000000000002,
            volume_db: -20.0,
            ..p
        };
        assert!(p.sounds_like(&snapped));
        assert!(!p.sounds_like(&Params { color: 1.75, ..p }));
        assert!(!p.sounds_like(&Params { lp_on: false, ..p }));
    }

    fn measured_rms(p: Params) -> f64 {
        let mut e = Engine::new(p, 48000.0);
        e.preroll(3.0);
        let mut buf = vec![0f32; 48000 * 2 * 30];
        e.render(&mut buf, 1.0);
        let vol = db_to_gain(p.volume_db);
        (buf.iter()
            .step_by(2)
            .map(|&x| (x as f64 / vol).powi(2))
            .sum::<f64>()
            / (buf.len() / 2) as f64)
            .sqrt()
    }

    #[test]
    fn normalization_hits_target() {
        for color in [-2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0] {
            let p = Params {
                color,
                lp_on: false,
                hp_on: true,
                hp_hz: 20.0,
                volume_db: 0.0,
                ..Params::default()
            };
            let rms = measured_rms(p);
            assert!(
                (rms / TARGET_RMS - 1.0).abs() < 0.08,
                "color {color}: rms {rms}"
            );
        }
        let rms = measured_rms(Params {
            volume_db: 0.0,
            ..Params::default()
        });
        assert!((rms / TARGET_RMS - 1.0).abs() < 0.08, "default: rms {rms}");
    }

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
}

#[cfg(test)]
mod bench {
    use super::*;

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

    #[test]
    fn render_is_fast_and_finite() {
        let p = Params {
            crackle_density: 800.0,
            waves_depth: 1.0,
            drift_octaves: 1.0,
            ..Params::default()
        };
        let mut e = Engine::new(p, 48000.0);
        let mut buf = vec![0f32; 48000 * 2 * 10];
        let t = std::time::Instant::now();
        e.render(&mut buf, 1.0);
        let el = t.elapsed();
        eprintln!("10 s of audio in {el:?}");
        assert!(buf.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        assert!(el < std::time::Duration::from_secs(1));
    }
}
