//! The words in the corner of the upper panel: what is playing.

use super::Scene;
use super::style::{PANEL_BG, mix};
use eframe::egui::text::LayoutJob;
use eframe::egui::{self, Align, Align2, FontId, Rect, Shape, pos2};

/// Below this width the legend would run into the title.
const LEGEND_MIN_WIDTH: f32 = 380.0;
/// What the spectrum's lines are.
const LEGEND: &str = "glow: measured · faint: peaks · dashed: designed";

/// How far down from the top of its panel the title and what is under it
/// reach.
pub fn height(scene: &Scene) -> f32 {
    let st = scene.style;
    let inset = (st.title_size * 0.3).round();
    let caption = scene.caption.map_or(0.0, |_| st.label_size * 1.3);
    12.0 + 2.0 * inset + st.title_size * 1.25 + caption
}

/// Paints the title into the top right of `rect`, and under it the scene's
/// caption. Without a caption, and if `legend`, the spectrum's lines are
/// explained there. `backed` when what is drawn in the panel can be bright
/// there.
pub fn paint(ui: &egui::Ui, rect: Rect, scene: &Scene, legend: bool, backed: bool) {
    let painter = ui.painter_at(rect);
    let st = scene.style;
    let inset = (st.title_size * 0.3).round();
    let corner = pos2(rect.right() - 12.0 - inset, rect.top() + 12.0 + inset);
    // Filled in below, once the size of the text is known.
    let backing = painter.add(Shape::Noop);
    let title = painter.text(
        corner,
        Align2::RIGHT_TOP,
        scene.title,
        FontId::proportional(st.title_size),
        st.title,
    );
    let below = pos2(corner.x, title.bottom() + 1.0);
    let mut text = title;
    match scene.caption {
        Some(caption) => {
            let mut job = LayoutJob::simple(
                caption.to_owned(),
                st.label_font(),
                mix(st.label, st.title, 0.4),
                (rect.width() - 56.0) * 0.75,
            );
            job.halign = Align::RIGHT;
            let galley = painter.layout_job(job);
            text = text.union(galley.rect.translate(below.to_vec2()));
            painter.galley(below, galley, st.label);
        }
        None if legend && rect.width() - 56.0 >= LEGEND_MIN_WIDTH => {
            painter.text(below, Align2::RIGHT_TOP, LEGEND, st.label_font(), st.label);
        }
        None => {}
    }
    // The spectrum's curves can run through a caption; keep it readable.
    if backed || scene.caption.is_some() {
        let behind = Shape::rect_filled(text.expand(inset), 6.0, PANEL_BG.gamma_multiply(0.8));
        painter.set(backing, behind);
    }
}
