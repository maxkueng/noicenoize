//! How the user wants the visuals colored.

use serde::{Deserialize, Serialize};

/// Base and highlight color pairs the user can pick from.
pub const PALETTES: [(&str, [u8; 3], [u8; 3]); 9] = [
    ("Ember", [225, 95, 45], [255, 210, 120]),
    ("Ocean", [25, 115, 200], [140, 230, 255]),
    ("Aurora", [35, 190, 135], [195, 150, 255]),
    ("Synthwave", [225, 55, 170], [80, 225, 255]),
    ("Forest", [70, 145, 70], [225, 230, 140]),
    ("Ice", [120, 165, 215], [240, 248, 255]),
    ("Amber", [200, 135, 35], [255, 232, 175]),
    ("Blood moon", [150, 15, 25], [255, 120, 70]),
    ("Graphite", [115, 115, 128], [240, 240, 245]),
];

/// How the recent history of the spectrum is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum History {
    /// A picture with time running down it, the level as color.
    #[default]
    Waterfall,
    /// Lines that come toward the viewer, the level as height.
    Landscape,
}

/// How the user wants the visuals colored. Saved with the settings.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// Take the colors from the noise color instead of `tint` and `hot`.
    pub follow_noise: bool,
    pub tint: [u8; 3],
    pub hot: [u8; 3],
    pub glow: f32,
    pub waterfall_gamma: f32,
    pub history: History,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            follow_noise: true,
            tint: [225, 95, 45],
            hot: [255, 210, 120],
            glow: 1.0,
            waterfall_gamma: 1.3,
            history: History::Waterfall,
        }
    }
}

/// The color that goes with noise of slope `alpha`: violet through white to
/// deep red.
pub fn noise_tint(alpha: f64) -> [u8; 3] {
    const STOPS: [(f64, [u8; 3]); 7] = [
        (-2.0, [150, 90, 230]),
        (-1.0, [80, 140, 255]),
        (0.0, [225, 225, 230]),
        (1.0, [245, 130, 170]),
        (2.0, [225, 95, 45]),
        (3.0, [210, 30, 30]),
        (4.0, [140, 15, 20]),
    ];
    let a = alpha.clamp(-2.0, 4.0);
    for pair in STOPS.windows(2) {
        let ((a0, c0), (a1, c1)) = (pair[0], pair[1]);
        if a <= a1 {
            let t = (a - a0) / (a1 - a0);
            return std::array::from_fn(|i| {
                (c0[i] as f64 + (c1[i] as f64 - c0[i] as f64) * t) as u8
            });
        }
    }
    STOPS[6].1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_from_before_the_landscape_still_load() {
        let old = r#"{"follow_noise":false,"tint":[1,2,3],"hot":[4,5,6],"glow":0.5,"waterfall_gamma":2.0}"#;
        let look: Look = serde_json::from_str(old).unwrap();
        assert_eq!(look.history, History::Waterfall);
        assert_eq!(look.tint, [1, 2, 3]);
    }

    #[test]
    fn noise_tint_hits_its_stops_and_clamps() {
        assert_eq!(noise_tint(2.0), [225, 95, 45]);
        assert_eq!(noise_tint(0.0), [225, 225, 230]);
        assert_eq!(noise_tint(-9.0), [150, 90, 230]);
        assert_eq!(noise_tint(9.0), [140, 15, 20]);
        assert_eq!(noise_tint(0.5), [235, 177, 200]);
    }
}
