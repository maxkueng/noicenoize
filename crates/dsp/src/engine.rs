//! The running signal chain: noise sources, filter state and modulation.

use crate::design::{Design, MAX_COLOR};
use crate::filter::{Biquad, BqState, butterworth, run_biquad};
use crate::params::{Params, db_to_gain};
use crate::rng::{Rng, seed};
use std::f64::consts::PI;

/// Modulation (swells, cutoff drift) is recomputed once per this many frames.
const MOD_BLOCK: usize = 32;

/// A change of filters is crossfaded: a small one, like a step of a slider
/// being dragged, over the short time, and a change to quite another sound
/// over the long one.
const FADE_SECS: (f64, f64) = (0.12, 1.5);
/// How far apart two sounds are, in dB, for the shortest and the longest fade.
const FADE_DB: (f64, f64) = (1.5, 12.0);
/// The depth of the swells follows its setting over about this long.
const DEPTH_SECS: f64 = 0.4;

#[derive(Clone, Copy)]
struct Channel {
    color: [f64; MAX_COLOR],
    hp: [BqState; 4],
    lp: [BqState; 4],
    eq: [BqState; 3],
}

impl Channel {
    const SILENT: Self = Self {
        color: [0.0; MAX_COLOR],
        hp: [BqState::ZERO; 4],
        lp: [BqState::ZERO; 4],
        eq: [BqState::ZERO; 3],
    };
}

/// The filters of one sound and what they remember: white noise goes in,
/// the sound at its level comes out.
#[derive(Clone)]
struct Chain {
    design: Design,
    /// The low-pass as designed: cutoff and order. The one that runs moves
    /// around it with the swells and the drift.
    lp: Option<(f64, u8)>,
    lp_live: [Biquad; 4],
    n_lp_live: usize,
    ch: [Channel; 2],
}

impl Chain {
    fn new(p: &Params, fs: f64) -> Self {
        Self {
            design: Design::new(p, fs),
            lp: p.lp_on.then_some((p.lp_hz, p.lp_order)),
            lp_live: [Biquad::default(); 4],
            n_lp_live: 0,
            ch: [Channel::SILENT; 2],
        }
    }

    /// Moves the low-pass to `mult` times its designed cutoff.
    fn tune(&mut self, mult: f64) {
        self.n_lp_live = match self.lp {
            Some((hz, order)) => {
                butterworth(self.design.fs, hz * mult, order, false, &mut self.lp_live)
            }
            None => 0,
        };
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
        y * d.norm
    }

    /// How a fade to `other` should go: how long it takes, by the largest
    /// difference between the two spectra (leaving out what is too quiet to
    /// hear), and how alike the two sounds are, from 0 for nothing in common
    /// to 1 for the same.
    fn fade_to(&self, other: &Chain) -> (f64, f64) {
        const POINTS: usize = 48;
        let hz = |i: usize| 20.0 * 1000f64.powf(i as f64 / (POINTS - 1) as f64);
        let spectrum = |c: &Chain| {
            let mut power = [0.0; POINTS];
            for (i, v) in power.iter_mut().enumerate() {
                *v = c.design.power_at(hz(i)) * c.design.norm.powi(2);
            }
            power
        };
        let db = |power: &[f64; POINTS]| {
            let db = power.map(|v| 10.0 * v.max(1e-30).log10());
            let floor = db.iter().fold(f64::MIN, |a, &b| a.max(b)) - 50.0;
            db.map(|v| v.max(floor))
        };
        let (a, b) = (spectrum(self), spectrum(other));
        let (a_db, b_db) = (db(&a), db(&b));
        let apart = (0..POINTS).fold(0.0, |d: f64, i| d.max((a_db[i] - b_db[i]).abs()));
        let t = ((apart - FADE_DB.0) / (FADE_DB.1 - FADE_DB.0)).clamp(0.0, 1.0);
        let secs = FADE_SECS.0 + (FADE_SECS.1 - FADE_SECS.0) * t;

        // The points lie evenly by pitch, so each stands for a band as wide
        // as its frequency.
        let (mut both, mut in_a, mut in_b) = (0.0, 0.0, 0.0);
        for i in 0..POINTS {
            both += hz(i) * (a[i] * b[i]).sqrt();
            in_a += hz(i) * a[i];
            in_b += hz(i) * b[i];
        }
        let alike = both / (in_a * in_b).sqrt().max(1e-30);
        (secs, alike.clamp(0.0, 1.0))
    }
}

/// Swells and drift laid out in advance so that they repeat exactly after
/// `len_s` seconds: a whole number of waves, and a drift that comes back to
/// where it started.
struct LoopPlan {
    len_s: f64,
    /// When each wave ends, in seconds from the start of the loop.
    wave_ends: Vec<f64>,
    /// Drift targets at equal intervals; after the last comes the first.
    drift: Vec<f64>,
    /// Frames rendered so far.
    pos: u64,
}

impl LoopPlan {
    fn new(p: &Params, len_s: f64, rng: &mut Rng) -> Self {
        let period = p.waves_period_s.max(0.5);
        let waves = ((len_s / period).round() as usize).max(1);
        let lengths: Vec<f64> = (0..waves).map(|_| 0.8 + 0.4 * rng.unit()).collect();
        let scale = len_s / lengths.iter().sum::<f64>();
        let mut end = 0.0;
        let mut wave_ends: Vec<f64> = lengths
            .iter()
            .map(|l| {
                end += l * scale;
                end
            })
            .collect();
        wave_ends[waves - 1] = len_s;
        let steps = ((len_s * p.drift_rate_hz.max(0.001)).round() as usize).max(1);
        let drift = (0..steps).map(|_| rng.unit() * 2.0 - 1.0).collect();
        Self {
            len_s,
            wave_ends,
            drift,
            pos: 0,
        }
    }

    /// Phase of the current wave (0..1) and the drift (-1..1), `t` seconds in.
    fn at(&self, t: f64) -> (f64, f64) {
        let t = t.rem_euclid(self.len_s);
        let i = self
            .wave_ends
            .partition_point(|&end| end <= t)
            .min(self.wave_ends.len() - 1);
        let start = if i == 0 { 0.0 } else { self.wave_ends[i - 1] };
        let phase = (t - start) / (self.wave_ends[i] - start);

        let n = self.drift.len();
        let x = t / self.len_s * n as f64;
        let k = (x as usize).min(n - 1);
        let e = 0.5 - 0.5 * (PI * (x - k as f64)).cos();
        let drift = self.drift[k] + (self.drift[(k + 1) % n] - self.drift[k]) * e;
        (phase.clamp(0.0, 1.0), drift)
    }
}

struct Leaving {
    chain: Chain,
    /// How much of it is left, 1 to 0, and how much less with each frame.
    left: f64,
    step: f64,
    /// How alike it and the new sound are, 0 to 1.
    alike: f64,
}

pub struct Engine {
    fs: f64,
    params: Params,
    chain: Chain,
    /// The sound before the last change of filters, while it fades out.
    leaving: Option<Leaving>,
    /// The filters are behind the settings: a change came during a fade.
    stale: bool,
    lp_mult: f64,
    depth_s: f64,
    crackle_env: [f64; 2],
    rng: [Rng; 2],
    rng_ctl: Rng,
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
    loop_plan: Option<LoopPlan>,
}

impl Engine {
    pub fn new(params: Params, fs: f64) -> Self {
        let s = seed();
        let mut e = Self {
            fs,
            params,
            vol_s: db_to_gain(params.volume_db),
            chain: Chain::new(&params, fs),
            leaving: None,
            stale: false,
            lp_mult: 1.0,
            depth_s: params.waves_depth.clamp(0.0, 1.0),
            crackle_env: [0.0; 2],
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
            loop_plan: None,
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
            self.stale = true;
            self.catch_up();
        }
    }

    /// Brings the filters up to the settings. If a fade is under way they
    /// wait for it to end, and it hurries.
    ///
    /// The new filters start from silence next to the old ones, and the
    /// sound fades from the old to the new. Putting new coefficients on
    /// filters that are running is what used to be done, and it could boom:
    /// what a filter remembers of a bright sound is far too much for a deep
    /// one.
    fn catch_up(&mut self) {
        if !self.stale {
            return;
        }
        if let Some(leaving) = &mut self.leaving {
            leaving.step = leaving.step.max(1.0 / (FADE_SECS.0 * self.fs));
            return;
        }
        self.stale = false;
        let mut chain = Chain::new(&self.params, self.fs);
        chain.tune(self.lp_mult);
        let (secs, alike) = chain.fade_to(&self.chain);
        self.leaving = Some(Leaving {
            chain: std::mem::replace(&mut self.chain, chain),
            left: 1.0,
            step: 1.0 / (secs * self.fs),
            alike,
        });
    }

    /// Makes the swells and the cutoff drift repeat exactly every `seconds`,
    /// so that a rendering of that length can loop. Call before rendering.
    pub fn set_loop(&mut self, seconds: f64) {
        self.depth_s = self.params.waves_depth.clamp(0.0, 1.0);
        self.loop_plan = Some(LoopPlan::new(&self.params, seconds, &mut self.rng_ctl));
        self.update_modulation(0);
        self.mod_amp_prev = self.mod_amp;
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

    /// Wave phase and drift when nothing has to repeat: each wave's length
    /// and each drift target is drawn as it comes.
    fn free_modulation(&mut self, dt: f64) -> (f64, f64) {
        let p = &self.params;
        self.waves_phase += dt / self.waves_period.max(0.5);
        if self.waves_phase >= 1.0 {
            self.waves_phase -= 1.0;
            let jitter = 0.8 + 0.4 * self.rng_ctl.unit();
            self.waves_period = p.waves_period_s * jitter;
        }
        self.drift_t += dt * p.drift_rate_hz.max(0.001);
        while self.drift_t >= 1.0 {
            self.drift_t -= 1.0;
            self.drift_prev = self.drift_next;
            self.drift_next = self.rng_ctl.unit() * 2.0 - 1.0;
        }
        let e = 0.5 - 0.5 * (PI * self.drift_t).cos();
        let drift = self.drift_prev + (self.drift_next - self.drift_prev) * e;
        (self.waves_phase, drift)
    }

    fn update_modulation(&mut self, frames: usize) {
        let dt = frames as f64 / self.fs;

        let (phase, drift) = match &mut self.loop_plan {
            Some(plan) => {
                plan.pos += frames as u64;
                plan.at(plan.pos as f64 / self.fs)
            }
            None => self.free_modulation(dt),
        };
        let p = &self.params;
        let w = Self::waves_shape(phase);
        // The depth glides, so that a change of preset in the trough of a
        // swell does not drop the level at once.
        let glide = 1.0 - (-dt / DEPTH_SECS).exp();
        self.depth_s += (p.waves_depth.clamp(0.0, 1.0) - self.depth_s) * glide;
        let depth = self.depth_s;

        self.mod_amp_prev = self.mod_amp;
        self.mod_amp = 1.0 - depth * 0.85 * (1.0 - w);

        self.lp_mult = 2f64.powf(depth * 1.5 * (w - 0.5) + p.drift_octaves * drift);
        self.chain.tune(self.lp_mult);
        if let Some(leaving) = &mut self.leaving {
            leaving.chain.tune(self.lp_mult);
        }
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

            self.vol_s += (vol_target - self.vol_s) * self.smooth_k;
            if self.gate < gate_target {
                self.gate = (self.gate + gate_step).min(gate_target);
            } else if self.gate > gate_target {
                self.gate = (self.gate - gate_step).max(gate_target);
            }

            let xl = self.rng[0].white();
            let xr = self.rng[1].white();
            let mut l = self.chain.filter(0, xl);
            let mut r = self.chain.filter(1, xr);
            if let Some(old) = &mut self.leaving {
                // Both sounds are made from the same noise. Where they are
                // alike they add up like one sound; where they are not, a
                // straight mix would be quieter half-way, so it is raised.
                let k = old.left * old.left * (3.0 - 2.0 * old.left);
                let mixed = k * k + (1.0 - k) * (1.0 - k) + 2.0 * k * (1.0 - k) * old.alike;
                let level = 1.0 / mixed.sqrt();
                l = (l + (old.chain.filter(0, xl) - l) * k) * level;
                r = (r + (old.chain.filter(1, xr) - r) * k) * level;
                old.left -= old.step;
                if old.left <= 0.0 {
                    self.leaving = None;
                    self.catch_up();
                }
            }
            let m = 0.5 * (l + r);
            let s = 0.5 * (l - r) * w;
            let mut yl = (m + s) * width_g * amp_mod;
            let mut yr = (m - s) * width_g * amp_mod;

            if crackle_lvl > 0.0 && crackle_p > 0.0 {
                if self.rng_ctl.unit() < crackle_p {
                    let u = self.rng_ctl.unit();
                    let amp = crackle_lvl * (0.05 + 0.95 * u * u * u);
                    let pan = self.rng_ctl.unit() * 0.5 * PI;
                    self.crackle_env[0] += amp * pan.cos();
                    self.crackle_env[1] += amp * pan.sin();
                }
                yl += self.crackle_env[0] * self.rng[0].white();
                yr += self.crackle_env[1] * self.rng[1].white();
            }
            self.crackle_env[0] *= self.crackle_decay;
            self.crackle_env[1] *= self.crackle_decay;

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
    use crate::design::TARGET_RMS;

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

    /// The loudest 5 ms in a rendering, as RMS of the left channel.
    fn loudest(buf: &[f32]) -> f64 {
        buf.chunks(480)
            .map(|c| {
                (c.iter()
                    .step_by(2)
                    .map(|&x| (x as f64).powi(2))
                    .sum::<f64>()
                    / 240.0)
                    .sqrt()
            })
            .fold(0.0, f64::max)
    }

    fn playing(p: Params) -> Engine {
        let mut e = Engine::new(p, 48000.0);
        e.set_gate(1.0);
        e.preroll(1.0);
        e
    }

    fn white() -> Params {
        Params {
            color: 0.0,
            hp_on: false,
            lp_on: false,
            ..Params::default()
        }
    }

    fn black() -> Params {
        Params {
            color: 3.0,
            hp_on: true,
            hp_hz: 22.0,
            lp_on: true,
            lp_hz: 90.0,
            ..Params::default()
        }
    }

    #[test]
    fn a_switch_from_bright_to_deep_does_not_boom() {
        let steady = |p| {
            let mut buf = vec![0f32; 48000 * 2 * 8];
            playing(p).render(&mut buf, 1.0);
            loudest(&buf)
        };
        let usual = steady(white()).max(steady(black()));
        // Swapping the filters under the sound made this 5 times as loud.
        for _ in 0..8 {
            let mut e = playing(white());
            e.set_params(black());
            let mut buf = vec![0f32; 48000 * 2 * 2];
            e.render(&mut buf, 1.0);
            assert!(e.leaving.is_none());
            let ratio = loudest(&buf) / usual;
            assert!(ratio < 1.5, "{ratio} times as loud as either sound");
        }
    }

    #[test]
    fn a_change_during_a_fade_arrives_after_it() {
        let mut e = playing(white());
        e.set_params(black());
        let mut buf = vec![0f32; 480 * 2];
        e.render(&mut buf, 1.0);
        // Mid-fade, a third sound is asked for, and then a fourth.
        let pink = Params {
            color: 1.0,
            ..white()
        };
        e.set_params(white());
        e.set_params(pink);
        assert!(e.leaving.is_some() && e.stale);
        // The fade under way hurries, and the one to the new sound begins.
        let mut buf = vec![0f32; (FADE_SECS.0 * 48000.0) as usize * 2 + 2];
        e.render(&mut buf, 1.0);
        assert!(e.leaving.is_some() && !e.stale);
        let mut buf = vec![0f32; (FADE_SECS.1 * 48000.0) as usize * 2 + 2];
        e.render(&mut buf, 1.0);
        assert!(e.leaving.is_none() && !e.stale);
        // What plays now is the last one asked for, at its usual level.
        let mut expected = playing(pink);
        let level = |e: &mut Engine| {
            let mut buf = vec![0f32; 48000 * 2 * 4];
            e.render(&mut buf, 1.0);
            (buf.iter().map(|&x| (x as f64).powi(2)).sum::<f64>() / buf.len() as f64).sqrt()
        };
        let (got, want) = (level(&mut e), level(&mut expected));
        assert!((got / want - 1.0).abs() < 0.1, "{got} for {want}");
        let highs = |e: &Engine| e.chain.design.power_at(8000.0) * e.chain.design.norm.powi(2);
        assert_eq!(highs(&e), highs(&expected));
    }

    #[test]
    fn a_fade_is_as_long_as_the_sounds_are_apart() {
        let chain = |p: Params| Chain::new(&p, 48000.0);
        let brown = Params::default();
        // A step of a slider being dragged.
        let nudged = Params {
            color: brown.color + 0.01,
            ..brown
        };
        assert_eq!(chain(brown).fade_to(&chain(nudged)).0, FADE_SECS.0);
        // Another sound altogether, either way round.
        assert_eq!(chain(white()).fade_to(&chain(black())).0, FADE_SECS.1);
        assert_eq!(chain(black()).fade_to(&chain(white())).0, FADE_SECS.1);
        // Something in between.
        let pinker = Params {
            color: brown.color - 0.25,
            ..brown
        };
        let between = chain(brown).fade_to(&chain(pinker)).0;
        assert!(FADE_SECS.0 < between && between < FADE_SECS.1, "{between}");
        // A sound is the same as itself, and white and black share little.
        assert!(chain(brown).fade_to(&chain(brown)).1 > 0.999);
        assert!(chain(white()).fade_to(&chain(black())).1 < 0.2);
    }

    #[test]
    fn a_loop_comes_round_exactly() {
        let p = Params {
            waves_depth: 1.0,
            waves_period_s: 10.0,
            drift_octaves: 1.0,
            drift_rate_hz: 0.1,
            ..Params::default()
        };
        let len = 127.0;
        let plan = LoopPlan::new(&p, len, &mut Rng::new(7));
        // A whole number of waves, none stretched out of its usual range.
        assert_eq!(plan.wave_ends.len(), 13);
        assert_eq!(*plan.wave_ends.last().unwrap(), len);
        let mut start = 0.0;
        for &end in &plan.wave_ends {
            assert!((7.0..13.0).contains(&(end - start)), "{}", end - start);
            start = end;
        }
        // The end runs into the start, and the next lap is the same as this one.
        let (phase_end, drift_end) = plan.at(len - 1e-6);
        let (phase_start, drift_start) = plan.at(1e-6);
        assert!(phase_end > 0.999 && phase_start < 0.001);
        assert!((drift_end - drift_start).abs() < 1e-4);
        for t in [0.0, 3.3, 60.0, 126.9] {
            let (a, b) = (plan.at(t), plan.at(t + len));
            assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
        }
        // No jumps anywhere in between.
        let mut prev = plan.at(0.0);
        for i in 1..(len as usize * 100) {
            let now = plan.at(i as f64 / 100.0);
            let wave = (Engine::waves_shape(now.0) - Engine::waves_shape(prev.0)).abs();
            assert!(wave < 0.02 && (now.1 - prev.1).abs() < 0.02, "at {i}");
            prev = now;
        }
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
