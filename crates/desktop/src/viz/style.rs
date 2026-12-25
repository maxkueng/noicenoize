//! The colors the painters use.

use eframe::egui::{Color32, FontId};
use noicenoize_core::look::{self, Look, Visual};

/// Background of each visual's panel.
pub const PANEL_BG: Color32 = Color32::from_rgb(11, 11, 14);

impl Style {
    /// The colors for `look` and noise of slope `alpha`.
    pub fn of(look: &Look, alpha: f64) -> Self {
        let base = if look.follow_noise {
            Style::from_tint(noise_tint(alpha))
        } else {
            Style {
                tint: rgb(look.tint),
                hot: rgb(look.hot),
                ..Style::from_tint(rgb(look.tint))
            }
        };
        Style {
            glow: look.glow,
            waterfall_gamma: look.waterfall_gamma,
            upper: look.upper,
            lower: look.lower,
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
    /// What the two panels beside the stereo field show.
    pub upper: Visual,
    pub lower: Visual,
    /// Axis labels and captions.
    pub label: Color32,
    pub label_size: f32,
    pub title: Color32,
    pub title_size: f32,
}

impl Style {
    pub fn from_tint(tint: Color32) -> Self {
        Self {
            tint,
            hot: mix(tint, Color32::WHITE, 0.55),
            glow: 1.0,
            waterfall_gamma: 1.3,
            upper: Visual::Spectrum,
            lower: Visual::Waterfall,
            label: Color32::from_gray(110),
            label_size: 11.0,
            title: Color32::from_gray(215),
            title_size: 15.0,
        }
    }

    /// Larger, brighter text: a video is mostly watched small.
    pub fn for_video(self) -> Self {
        Self {
            label: Color32::from_gray(150),
            label_size: 13.0,
            title: Color32::from_gray(240),
            title_size: 26.0,
            ..self
        }
    }

    pub fn label_font(&self) -> FontId {
        FontId::proportional(self.label_size)
    }

    /// For numbers that change, so they don't jitter sideways.
    pub fn number_font(&self) -> FontId {
        FontId::monospace(self.label_size)
    }
}

/// The color that goes with noise of slope `alpha`.
pub fn noise_tint(alpha: f64) -> Color32 {
    rgb(look::noise_tint(alpha))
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
