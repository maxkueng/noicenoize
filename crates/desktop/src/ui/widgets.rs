//! Small pieces the panels share.

use eframe::egui::{self, Color32, Response, Slider, WidgetText, vec2};

/// A slider with its label.
pub fn slider(
    ui: &mut egui::Ui,
    enabled: bool,
    label: impl Into<WidgetText>,
    slider: Slider<'_>,
) -> Response {
    ui.add_enabled(enabled, slider.text(label))
}

/// A small gradient from `a` to `b`, to show a pair of colors.
pub fn swatch(ui: &mut egui::Ui, a: Color32, b: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(22.0, 12.0), egui::Sense::hover());
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.left_bottom(), a);
    m.colored_vertex(r.right_top(), b);
    m.colored_vertex(r.right_bottom(), b);
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    ui.painter().add(egui::Shape::mesh(m));
}
