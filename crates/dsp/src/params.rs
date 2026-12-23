//! The user-facing description of a sound.

use serde::{Deserialize, Serialize};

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

impl Params {
    /// What shapes the sound, in one line, e.g.
    /// `−5.1 dB/octave · low-pass 900 Hz · waves every 10 s`.
    pub fn summary(&self) -> String {
        let hz = |f: f64| {
            if f < 1000.0 {
                format!("{f:.0} Hz")
            } else {
                format!("{} kHz", (f / 100.0).round() / 10.0)
            }
        };
        let db = |g: f64| format!("{}{:.0} dB", if g < 0.0 { '−' } else { '+' }, g.abs());
        let slope = -self.color * 10.0 * 2f64.log10();
        let mut parts = vec![if slope.abs() < 0.05 {
            "flat".to_string()
        } else {
            format!(
                "{}{:.1} dB/octave",
                if slope < 0.0 { '−' } else { '+' },
                slope.abs()
            )
        }];
        if self.hp_on {
            parts.push(format!("high-pass {}", hz(self.hp_hz)));
        }
        if self.lp_on {
            parts.push(format!("low-pass {}", hz(self.lp_hz)));
        }
        if self.low_shelf_db.abs() >= 0.5 {
            parts.push(format!("lows {}", db(self.low_shelf_db)));
        }
        if self.mid_db.abs() >= 0.5 {
            parts.push(format!("{} {}", hz(self.mid_hz), db(self.mid_db)));
        }
        if self.high_shelf_db.abs() >= 0.5 {
            parts.push(format!("highs {}", db(self.high_shelf_db)));
        }
        if self.waves_depth > 0.0 {
            parts.push(format!("waves every {:.0} s", self.waves_period_s));
        }
        if self.drift_octaves > 0.0 {
            parts.push("drifting".into());
        }
        if self.crackle_density > 0.0 && self.crackle_level > 0.0 {
            parts.push("crackle".into());
        }
        if self.width < 0.995 {
            parts.push(format!("width {:.0}%", self.width * 100.0));
        }
        parts.join(" · ")
    }
}

/// Everyday name for a spectral slope `alpha` (power ∝ 1/f^alpha).
pub fn color_name(alpha: f64) -> &'static str {
    match alpha {
        a if a < -1.5 => "violet",
        a if a < -0.5 => "blue",
        a if a < 0.5 => "white",
        a if a < 1.5 => "pink",
        a if a < 2.5 => "brown / red",
        _ => "black",
    }
}

pub fn db_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_names_what_is_on() {
        let p = Params {
            color: 1.7,
            lp_hz: 900.0,
            hp_on: false,
            waves_depth: 0.85,
            waves_period_s: 10.0,
            ..Params::default()
        };
        assert_eq!(
            p.summary(),
            "−5.1 dB/octave · low-pass 900 Hz · waves every 10 s"
        );
        let flat = Params {
            color: 0.0,
            hp_on: false,
            lp_hz: 1400.0,
            mid_db: -6.0,
            width: 0.5,
            ..Params::default()
        };
        assert_eq!(
            flat.summary(),
            "flat · low-pass 1.4 kHz · 1 kHz −6 dB · width 50%"
        );
    }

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
}
