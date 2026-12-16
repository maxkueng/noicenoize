//! Colors: the user's choices ([`Look`]) and what the painters use ([`Style`]).

use eframe::egui::{Color32, FontId};
use serde::{Deserialize, Serialize};

/// Background of each visual's panel.
pub const PANEL_BG: Color32 = Color32::from_rgb(11, 11, 14);
/// Axis labels and captions.
pub const LABEL: Color32 = Color32::from_gray(110);

pub fn label_font() -> FontId {
    FontId::proportional(11.0)
}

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
}

impl Default for Look {
    fn default() -> Self {
        Self {
            follow_noise: true,
            tint: [225, 95, 45],
            hot: [255, 210, 120],
            glow: 1.0,
            waterfall_gamma: 1.3,
        }
    }
}

impl Look {
    /// The colors to paint with for noise of slope `alpha`.
    pub fn style(&self, alpha: f64) -> Style {
        let base = if self.follow_noise {
            Style::from_tint(noise_tint(alpha))
        } else {
            Style {
                tint: rgb(self.tint),
                hot: rgb(self.hot),
                ..Style::from_tint(rgb(self.tint))
            }
        };
        Style {
            glow: self.glow,
            waterfall_gamma: self.waterfall_gamma,
            ..base
        }
    }
}

/// Resolved colors for one frame.
#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub tint: Color32,
    pub hot: Color32,
    pub glow: f32,
    pub waterfall_gamma: f32,
}

impl Style {
    pub fn from_tint(tint: Color32) -> Self {
        Self {
            tint,
            hot: mix(tint, Color32::WHITE, 0.55),
            glow: 1.0,
            waterfall_gamma: 1.3,
        }
    }
}

/// The color that goes with noise of slope `alpha`: violet through white to deep red.
pub fn noise_tint(alpha: f64) -> Color32 {
    let stops: [(f64, [u8; 3]); 7] = [
        (-2.0, [150, 90, 230]),
        (-1.0, [80, 140, 255]),
        (0.0, [225, 225, 230]),
        (1.0, [245, 130, 170]),
        (2.0, [225, 95, 45]),
        (3.0, [210, 30, 30]),
        (4.0, [140, 15, 20]),
    ];
    let a = alpha.clamp(-2.0, 4.0);
    for w in stops.windows(2) {
        let ((a0, c0), (a1, c1)) = (w[0], w[1]);
        if a <= a1 {
            return mix(rgb(c0), rgb(c1), ((a - a0) / (a1 - a0)) as f32);
        }
    }
    rgb(stops[6].1)
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Black → dim tint → tint → highlight → near white.
pub fn heat(v: f32, st: &Style) -> Color32 {
    let v = v.clamp(0.0, 1.0);
    let black = Color32::from_rgb(5, 5, 9);
    let dim = mix(black, st.tint, 0.3);
    match v {
        v if v < 0.35 => mix(black, dim, v / 0.35),
        v if v < 0.7 => mix(dim, st.tint, (v - 0.35) / 0.35),
        v if v < 0.9 => mix(st.tint, st.hot, (v - 0.7) / 0.2),
        v => mix(st.hot, mix(st.hot, Color32::WHITE, 0.7), (v - 0.9) / 0.1),
    }
}
