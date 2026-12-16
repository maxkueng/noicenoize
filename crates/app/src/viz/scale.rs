//! The axes the spectrum and the waterfall share.

use eframe::egui::Rect;

/// Lowest frequency shown.
pub const F_MIN: f64 = 10.0;
pub const DB_TOP: f32 = -20.0;
pub const DB_BOTTOM: f32 = -160.0;
/// Number of points along the frequency axis, evenly spaced in log frequency.
pub const POINTS: usize = 480;

pub const FREQ_TICKS: [(f64, &str); 10] = [
    (20.0, "20"),
    (50.0, "50"),
    (100.0, "100"),
    (200.0, "200"),
    (500.0, "500"),
    (1000.0, "1k"),
    (2000.0, "2k"),
    (5000.0, "5k"),
    (10000.0, "10k"),
    (20000.0, "20k"),
];

/// Highest frequency shown at sample rate `fs`.
pub fn f_max(fs: f64) -> f64 {
    (fs / 2.0).min(22000.0)
}

/// Center frequency of point `i`.
pub fn freq_at(i: usize, f_max: f64) -> f64 {
    F_MIN * ((f_max / F_MIN).ln() * (i as f64 + 0.5) / POINTS as f64).exp()
}

/// Where frequency `f` sits horizontally in `plot`.
pub fn freq_x(plot: Rect, f: f64, f_max: f64) -> f32 {
    plot.left() + plot.width() * ((f / F_MIN).ln() / (f_max / F_MIN).ln()) as f32
}
