//! Draws the stereo field as a fading cloud, with level and correlation meters.

use super::style::{LABEL, PANEL_BG, Style, label_font, mix};
use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Mesh, Rect, Shape, Stroke, TextureHandle,
    TextureOptions, pos2, vec2,
};
use noicenoize_core::analysis::StereoField;
use noicenoize_core::analysis::stereo::{CLOUD, CLOUD_SPAN};

/// Height of the meters under the cloud.
const METERS_HEIGHT: f32 = 96.0;

#[derive(Default)]
pub struct StereoView {
    tex: Option<TextureHandle>,
}

impl StereoView {
    fn paint_cloud(&mut self, field: &mut StereoField, ctx: &egui::Context, st: Style) {
        let pixels: Vec<Color32> = field
            .cloud_image()
            .into_iter()
            .map(|t| {
                let c = mix(st.tint, st.hot, t * t);
                let a = (t * 0.9 * st.glow).min(1.0);
                Color32::from_rgba_premultiplied(
                    (c.r() as f32 * a) as u8,
                    (c.g() as f32 * a) as u8,
                    (c.b() as f32 * a) as u8,
                    0,
                )
            })
            .collect();
        let image = ColorImage::new([CLOUD, CLOUD], pixels);
        match &mut self.tex {
            Some(t) => t.set(image, TextureOptions::LINEAR),
            None => self.tex = Some(ctx.load_texture("cloud", image, TextureOptions::LINEAR)),
        }
    }

    pub fn paint(&mut self, field: &mut StereoField, ui: &egui::Ui, rect: Rect, st: Style) {
        self.paint_cloud(field, ui.ctx(), st);
        let (levels, corr) = (field.level(), field.correlation());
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

        let level = ((levels[0] + levels[1]) * 0.5 * 6.0).min(1.0);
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
        for (name, v) in [("L", levels[0]), ("R", levels[1])] {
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
        let x = bar.center().x + bar.width() * 0.5 * corr.clamp(-1.0, 1.0);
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
            format!("{:+.2}", corr),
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
