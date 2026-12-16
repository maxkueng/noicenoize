//! Small pieces the panels share.

use eframe::egui::{self, Color32, Response, Slider, WidgetText, vec2};

/// A slider with its label. In the narrow layout the label gets its own line,
/// so the slider can use the full width.
pub fn slider(
    ui: &mut egui::Ui,
    narrow: bool,
    enabled: bool,
    label: impl Into<WidgetText>,
    slider: Slider<'_>,
) -> Response {
    if !narrow {
        return ui.add_enabled(enabled, slider.text(label));
    }
    ui.add_enabled_ui(enabled, |ui| {
        ui.label(label);
        fill_width(ui);
        ui.add(slider)
    })
    .inner
}

/// Makes the sliders that follow in `ui` take all the width that is left,
/// allowing for the value shown next to them.
pub fn fill_width(ui: &mut egui::Ui) {
    let spacing = ui.spacing();
    let value_width =
        spacing.interact_size.x + 2.0 * spacing.button_padding.x + spacing.item_spacing.x;
    ui.spacing_mut().slider_width = (ui.available_width() - value_width).max(80.0);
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
