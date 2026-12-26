//! The "Visuals" section: which visuals, their colors, glow and contrast.

use super::widgets::{slider, swatch};
use crate::app::NoiseApp;
use crate::viz::{Style, noise_tint, rgb};
use eframe::egui::{self, Slider};
use noicenoize_core::look::{Look, PALETTES, Visual};

impl NoiseApp {
    pub fn visuals_section(&mut self, ui: &mut egui::Ui) {
        let auto = noise_tint(self.session.settings.params.color);
        let look = &mut self.session.settings.look;
        ui.horizontal(|ui| {
            swatch(ui, auto, Style::from_tint(auto).hot);
            if ui
                .selectable_label(look.follow_noise, "Noise color")
                .on_hover_text("Follows the color slider")
                .clicked()
            {
                look.follow_noise = true;
            }
        });
        egui::Grid::new("palettes")
            .num_columns(3)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for (i, (name, tint, hot)) in PALETTES.iter().enumerate() {
                    ui.horizontal(|ui| {
                        swatch(ui, rgb(*tint), rgb(*hot));
                        let on = !look.follow_noise && look.tint == *tint && look.hot == *hot;
                        if ui.selectable_label(on, *name).clicked() {
                            look.follow_noise = false;
                            look.tint = *tint;
                            look.hot = *hot;
                        }
                    });
                    if i % 3 == 2 {
                        ui.end_row();
                    }
                }
            });
        ui.horizontal(|ui| {
            ui.label("Custom");
            let a = egui::color_picker::color_edit_button_srgb(ui, &mut look.tint)
                .on_hover_text("Base color");
            let b = egui::color_picker::color_edit_button_srgb(ui, &mut look.hot)
                .on_hover_text("Highlight color");
            if a.changed() || b.changed() {
                look.follow_noise = false;
            }
        });
        egui::Grid::new("panels")
            .num_columns(2)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for (name, panel) in [("Top", &mut look.upper), ("Bottom", &mut look.lower)] {
                    ui.label(name);
                    let shown = Visual::ALL
                        .iter()
                        .find(|v| v.0 == *panel)
                        .map_or("", |v| v.1);
                    egui::ComboBox::from_id_salt(name)
                        .width(110.0)
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            for (visual, label) in Visual::ALL {
                                ui.selectable_value(panel, visual, label).on_hover_text(
                                    match visual {
                                        Visual::Spectrum => "The sound of this moment",
                                        Visual::Waterfall => "The last 30 seconds, as colors",
                                        Visual::Landscape => {
                                            "The last seconds as lines that come toward you"
                                        }
                                    },
                                );
                            }
                        });
                    ui.end_row();
                }
            });
        slider(ui, true, "glow", Slider::new(&mut look.glow, 0.0..=2.5));
        slider(
            ui,
            true,
            "waterfall contrast",
            Slider::new(&mut look.waterfall_gamma, 0.4..=3.0)
                .logarithmic(true)
                .custom_formatter(|v, _| format!("{v:.2}")),
        );
        if ui.small_button("Reset visuals").clicked() {
            *look = Look::default();
        }
    }
}
