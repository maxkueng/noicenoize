//! The stereo field as a fading cloud, with level and correlation meters.

use super::style::{LABEL, PANEL_BG, Style, label_font, mix};
use crate::audio::SCOPE_LEN;
use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Mesh, Rect, Shape, Stroke, TextureHandle,
    TextureOptions, pos2, vec2,
};

/// Frames at the end of the scope that the meters and the cloud look at.
const LEVEL_N: usize = 4096;
const GONIO_N: usize = 4096;
/// The cloud is a `CLOUD` × `CLOUD` density map covering ±`CLOUD_SPAN`.
const CLOUD: usize = 96;
const CLOUD_SPAN: f32 = 1.15;
const CLOUD_FADE_SECS: f64 = 0.9;
/// Height of the meters under the cloud.
const METERS_HEIGHT: f32 = 96.0;

pub struct StereoField {
    /// Smoothed RMS per ear.
    level: [f32; 2],
    /// Smoothed correlation between the ears: +1 mono, 0 fully wide.
    corr: f32,
    /// Automatic zoom that keeps the cloud filling its circle.
    gain: f32,
    cloud: Vec<f32>,
    cloud_peak: f32,
    tex: Option<TextureHandle>,
}

impl StereoField {
    pub fn new() -> Self {
        Self {
            level: [0.0; 2],
            corr: 0.0,
            gain: 1.0,
            cloud: vec![0.0; CLOUD * CLOUD],
            cloud_peak: 1e-6,
            tex: None,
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

    fn paint_cloud(&mut self, ctx: &egui::Context, st: Style) {
        let tint = st.tint;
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

        let hot = st.hot;
        let mid = (n as f32 - 1.0) / 2.0;
        let pixels: Vec<Color32> = blurred
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let (x, y) = ((i % n) as f32 - mid, (i / n) as f32 - mid);
                let edge =
                    (1.0 - ((x * x + y * y).sqrt() / mid - 0.85).max(0.0) / 0.15).clamp(0.0, 1.0);
                let t = (v / self.cloud_peak).clamp(0.0, 1.0).powf(0.55) * edge;
                let c = mix(tint, hot, t * t);
                let a = (t * 0.9 * st.glow).min(1.0);
                Color32::from_rgba_premultiplied(
                    (c.r() as f32 * a) as u8,
                    (c.g() as f32 * a) as u8,
                    (c.b() as f32 * a) as u8,
                    0,
                )
            })
            .collect();
        let image = ColorImage::new([n, n], pixels);
        match &mut self.tex {
            Some(t) => t.set(image, TextureOptions::LINEAR),
            None => self.tex = Some(ctx.load_texture("cloud", image, TextureOptions::LINEAR)),
        }
    }

    pub fn paint(&mut self, ui: &egui::Ui, rect: Rect, st: Style) {
        self.paint_cloud(ui.ctx(), st);
        let tint = st.tint;
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, PANEL_BG);
        let label = LABEL;
        let font = label_font();

        let area = Rect::from_min_max(
            rect.min + vec2(10.0, 10.0),
            pos2(rect.right() - 10.0, rect.bottom() - METERS_HEIGHT),
        );
        let radius = (area.width().min(area.height()) * 0.5 - 6.0).max(10.0);
        let c = area.center();

        let level = ((self.level[0] + self.level[1]) * 0.5 * 6.0).min(1.0);
        let mut fan = Mesh::default();
        fan.colored_vertex(
            c,
            tint.gamma_multiply((0.10 + 0.25 * level) * st.glow)
                .additive(),
        );
        let seg = 64;
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            fan.colored_vertex(
                c + vec2(a.cos(), a.sin()) * radius * 1.15,
                Color32::TRANSPARENT,
            );
            if i > 0 {
                fan.add_triangle(0, i as u32, i as u32 + 1);
            }
        }
        painter.add(Shape::mesh(fan));

        let guide = Stroke::new(1.0, Color32::from_white_alpha(18));
        painter.circle_stroke(c, radius, guide);
        painter.circle_stroke(c, radius * 0.5, guide);
        let d = radius * std::f32::consts::FRAC_1_SQRT_2;
        painter.line_segment([c + vec2(-d, -d), c + vec2(d, d)], guide);
        painter.line_segment([c + vec2(d, -d), c + vec2(-d, d)], guide);
        painter.line_segment([c + vec2(0.0, -radius), c + vec2(0.0, radius)], guide);
        painter.text(
            c + vec2(-d - 4.0, -d - 4.0),
            Align2::RIGHT_BOTTOM,
            "L",
            font.clone(),
            label,
        );
        painter.text(
            c + vec2(d + 4.0, -d - 4.0),
            Align2::LEFT_BOTTOM,
            "R",
            font.clone(),
            label,
        );
        painter.text(
            c + vec2(0.0, -radius - 2.0),
            Align2::CENTER_BOTTOM,
            "mono",
            font.clone(),
            label,
        );

        if let Some(tex) = &self.tex {
            let half = radius * CLOUD_SPAN;
            let r = Rect::from_center_size(c, vec2(half * 2.0, half * 2.0));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(tex.id(), r, uv, Color32::WHITE);
        }

        let mut y = rect.bottom() - METERS_HEIGHT + 8.0;
        let bar_l = rect.left() + 28.0;
        let bar_r = rect.right() - 58.0;
        for (name, v) in [("L", self.level[0]), ("R", self.level[1])] {
            let db = 20.0 * v.max(1e-6).log10();
            let t = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
            let bar = Rect::from_min_max(pos2(bar_l, y), pos2(bar_r, y + 10.0));
            painter.rect_filled(bar, 3.0, Color32::from_gray(24));
            let mut m = Mesh::default();
            let fill =
                Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * t, bar.bottom()));
            let (c0, c1) = (tint.gamma_multiply(0.35), mix(tint, st.hot, 0.6 * t));
            m.colored_vertex(fill.left_top(), c0);
            m.colored_vertex(fill.left_bottom(), c0);
            m.colored_vertex(fill.right_top(), c1);
            m.colored_vertex(fill.right_bottom(), c1);
            m.add_triangle(0, 1, 2);
            m.add_triangle(1, 2, 3);
            painter.add(Shape::mesh(m));
            painter.text(
                pos2(rect.left() + 12.0, bar.center().y),
                Align2::CENTER_CENTER,
                name,
                font.clone(),
                label,
            );
            let txt = if db < -59.0 {
                "  -∞".to_string()
            } else {
                format!("{db:5.1}")
            };
            painter.text(
                pos2(bar_r + 6.0, bar.center().y),
                Align2::LEFT_CENTER,
                txt,
                FontId::monospace(11.0),
                label,
            );
            y += 16.0;
        }

        y += 10.0;
        let bar = Rect::from_min_max(pos2(bar_l, y), pos2(bar_r, y + 8.0));
        painter.rect_filled(bar, 3.0, Color32::from_gray(24));
        painter.line_segment(
            [
                pos2(bar.center().x, bar.top() - 2.0),
                pos2(bar.center().x, bar.bottom() + 2.0),
            ],
            Stroke::new(1.0, Color32::from_gray(60)),
        );
        let x = bar.center().x + bar.width() * 0.5 * self.corr.clamp(-1.0, 1.0);
        painter.circle_filled(pos2(x, bar.center().y), 5.0, mix(tint, st.hot, 0.7));
        painter.text(
            pos2(rect.left() + 12.0, bar.center().y),
            Align2::CENTER_CENTER,
            "φ",
            font.clone(),
            label,
        );
        painter.text(
            pos2(bar_r + 6.0, bar.center().y),
            Align2::LEFT_CENTER,
            format!("{:+.2}", self.corr),
            FontId::monospace(11.0),
            label,
        );
        painter.text(
            pos2(bar.left(), bar.bottom() + 4.0),
            Align2::LEFT_TOP,
            "−1",
            font.clone(),
            label,
        );
        painter.text(
            pos2(bar.center().x, bar.bottom() + 4.0),
            Align2::CENTER_TOP,
            "wide",
            font.clone(),
            label,
        );
        painter.text(
            pos2(bar.right(), bar.bottom() + 4.0),
            Align2::RIGHT_TOP,
            "mono",
            font,
            label,
        );
    }
}
