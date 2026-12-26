//! Draws the last 30 seconds of the spectrum, newest on top.

use super::style::{PANEL_BG, heat};
use super::{Scene, freq_x};
use eframe::egui::{
    self, Align2, Color32, ColorImage, Rect, Stroke, TextureHandle, TextureOptions, pos2,
};
use noicenoize_core::analysis::waterfall::{ROW_SECS, ROWS};
use noicenoize_core::analysis::{FREQ_TICKS, POINTS, Waterfall};

#[derive(Default)]
pub struct WaterfallView {
    tex: Option<TextureHandle>,
}

impl WaterfallView {
    /// `axis`: write the frequencies under it. Right under a spectrum it
    /// shares that one's.
    pub fn paint(
        &mut self,
        waterfall: &Waterfall,
        ui: &egui::Ui,
        rect: Rect,
        plot_x: (f32, f32),
        scene: &Scene,
        axis: bool,
    ) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, PANEL_BG);
        let plot = Rect::from_min_max(
            pos2(plot_x.0, rect.top() + 8.0),
            pos2(plot_x.1, rect.bottom() - if axis { 24.0 } else { 8.0 }),
        );

        let st = scene.style;
        let lut: Vec<Color32> = (0..256)
            .map(|i| heat((i as f32 / 255.0).powf(st.waterfall_gamma), &st))
            .collect();
        let mut pixels = Vec::with_capacity(POINTS * ROWS);
        for row in waterfall.rows() {
            pixels.extend(row.iter().map(|&v| lut[(v * 255.0) as usize]));
        }
        let image = ColorImage::new([POINTS, ROWS], pixels);
        let tex = match &mut self.tex {
            Some(t) => {
                t.set(image, TextureOptions::LINEAR);
                t
            }
            None => self.tex.insert(ui.ctx().load_texture(
                "waterfall",
                image,
                TextureOptions::LINEAR,
            )),
        };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(tex.id(), plot, uv, Color32::WHITE);

        let label = scene.style.label;
        let font = scene.style.label_font();
        let grid = Stroke::new(1.0, Color32::from_white_alpha(14));
        for (f, t) in FREQ_TICKS {
            if f <= scene.f_max {
                let x = freq_x(plot, f, scene.f_max);
                painter.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], grid);
                if axis {
                    let under = pos2(x, plot.bottom() + 4.0);
                    painter.text(under, Align2::CENTER_TOP, t, font.clone(), label);
                }
            }
        }
        let secs = ROWS as f64 * ROW_SECS;
        for (frac, t) in [
            (0.0, "now".to_string()),
            (0.5, format!("-{:.0}s", secs / 2.0)),
            (1.0, format!("-{secs:.0}s")),
        ] {
            let y = plot.top() + plot.height() * frac;
            let align = match frac {
                0.0 => Align2::RIGHT_TOP,
                1.0 => Align2::RIGHT_BOTTOM,
                _ => Align2::RIGHT_CENTER,
            };
            painter.text(pos2(plot.left() - 6.0, y), align, t, font.clone(), label);
        }
    }
}
