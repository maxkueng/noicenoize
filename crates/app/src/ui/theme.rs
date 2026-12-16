//! The dark theme, and the larger controls used on touch screens.

use eframe::egui::{self, vec2};

pub fn apply(ctx: &egui::Context, touch: bool) {
    ctx.set_theme(egui::Theme::Dark);
    if touch {
        ctx.all_styles_mut(finger_sized);
    }
}

/// egui's defaults suit a mouse pointer. Fingers need bigger targets, more
/// space between them, and larger text at phone viewing distance.
fn finger_sized(style: &mut egui::Style) {
    for font in style.text_styles.values_mut() {
        font.size *= 1.2;
    }
    let spacing = &mut style.spacing;
    spacing.interact_size = vec2(56.0, 36.0);
    spacing.button_padding = vec2(12.0, 8.0);
    spacing.item_spacing = vec2(10.0, 10.0);
    spacing.icon_width = 24.0;
    spacing.icon_width_inner = 14.0;
    spacing.slider_width = 150.0;
    spacing.slider_rail_height = 10.0;
    spacing.combo_height = 320.0;
}
