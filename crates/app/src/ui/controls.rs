//! The controls panel: presets and everything that shapes the sound.

use super::NoiseApp;
use super::widgets::slider;
use crate::presets::{self, Preset};
use eframe::egui::{self, Slider};
use noicenoize_dsp::{Params, color_name};
use std::ops::RangeInclusive;

impl NoiseApp {
    pub(super) fn controls(&mut self, ui: &mut egui::Ui) {
        let section =
            |title: &str, open: bool| egui::CollapsingHeader::new(title).default_open(open);
        section("Presets", true).show(ui, |ui| self.presets_section(ui));
        section("Color", true).show(ui, |ui| self.color_section(ui));
        section("Filters", true).show(ui, |ui| self.filters_section(ui));
        section("EQ", false).show(ui, |ui| self.eq_section(ui));
        section("Space & motion", true).show(ui, |ui| self.motion_section(ui));
        section("Visuals", false).show(ui, |ui| self.visuals_section(ui));
        section("Export WAV", false).show(ui, |ui| self.export_section(ui));

        ui.add_space(8.0);
        if ui
            .button(format!("Reset to {}", presets::DEFAULT_NAME))
            .clicked()
        {
            self.load_preset(Preset {
                name: presets::DEFAULT_NAME.into(),
                params: Params::default(),
            });
        }
    }

    /// Switches to a preset's sound. The volume stays where the user set it.
    fn load_preset(&mut self, preset: Preset) {
        self.settings.params = Params {
            volume_db: self.settings.params.volume_db,
            ..preset.params
        };
        self.settings.preset_name = preset.name;
    }

    fn presets_section(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        let mut load = None;
        ui.horizontal_wrapped(|ui| {
            for pr in &self.builtins {
                let current = s.preset_name == pr.name && s.params.sounds_like(&pr.params);
                if ui.selectable_label(current, &pr.name).clicked() {
                    load = Some(pr.clone());
                }
            }
        });
        if !s.presets.is_empty() {
            ui.separator();
            let mut delete = None;
            for (i, pr) in s.presets.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.small_button("✖").on_hover_text("Delete").clicked() {
                        delete = Some(i);
                    }
                    if ui
                        .selectable_label(s.preset_name == pr.name, &pr.name)
                        .clicked()
                    {
                        load = Some(pr.clone());
                    }
                });
            }
            if let Some(i) = delete {
                s.presets.remove(i);
            }
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_preset_name)
                    .hint_text("name")
                    .desired_width(150.0),
            );
            let name = self.new_preset_name.trim().to_string();
            if ui
                .add_enabled(!name.is_empty(), egui::Button::new("Save preset"))
                .clicked()
            {
                let preset = Preset {
                    name: name.clone(),
                    params: s.params,
                };
                match s.presets.iter_mut().find(|x| x.name == name) {
                    Some(existing) => *existing = preset,
                    None => s.presets.push(preset),
                }
                s.preset_name = name;
                self.new_preset_name.clear();
            }
        });
        if let Some(preset) = load {
            self.load_preset(preset);
        }
    }

    fn color_section(&mut self, ui: &mut egui::Ui) {
        let narrow = self.narrow;
        let p = &mut self.settings.params;
        slider(
            ui,
            narrow,
            true,
            format!("slope · {}", color_name(p.color)),
            Slider::new(&mut p.color, -2.0..=4.0).step_by(0.05),
        )
        .on_hover_text(
            "Power ∝ 1/f^α. 0 white, 1 pink, 2 brown/red, >2 darker. Negative: blue/violet.",
        );
        ui.weak(format!("{:+.1} dB/octave", -3.0103 * p.color));
        slider(
            ui,
            narrow,
            true,
            "slope starts at",
            freq(&mut p.color_floor_hz, 1.0..=200.0).max_decimals(1),
        )
        .on_hover_text("Below this frequency the spectrum is flat. Lower = more sub-bass rumble.");
    }

    fn filters_section(&mut self, ui: &mut egui::Ui) {
        let narrow = self.narrow;
        let p = &mut self.settings.params;
        let hp = Filter {
            name: "High-pass",
            on: &mut p.hp_on,
            hz: &mut p.hp_hz,
            order: &mut p.hp_order,
        };
        hp.show(ui, narrow, 10.0..=2000.0);
        let lp = Filter {
            name: "Low-pass",
            on: &mut p.lp_on,
            hz: &mut p.lp_hz,
            order: &mut p.lp_order,
        };
        lp.show(ui, narrow, 30.0..=20000.0);
    }

    fn eq_section(&mut self, ui: &mut egui::Ui) {
        let narrow = self.narrow;
        let p = &mut self.settings.params;
        slider(ui, narrow, true, "low shelf", gain(&mut p.low_shelf_db));
        slider(
            ui,
            narrow,
            true,
            "low freq",
            freq(&mut p.low_shelf_hz, 20.0..=1000.0),
        );
        slider(ui, narrow, true, "mid peak", gain(&mut p.mid_db));
        slider(
            ui,
            narrow,
            true,
            "mid freq",
            freq(&mut p.mid_hz, 30.0..=12000.0),
        );
        slider(
            ui,
            narrow,
            true,
            "mid Q",
            Slider::new(&mut p.mid_q, 0.2..=10.0).logarithmic(true),
        );
        slider(ui, narrow, true, "high shelf", gain(&mut p.high_shelf_db));
        slider(
            ui,
            narrow,
            true,
            "high freq",
            freq(&mut p.high_shelf_hz, 1000.0..=18000.0),
        );
        if ui.small_button("Flatten").clicked() {
            p.low_shelf_db = 0.0;
            p.mid_db = 0.0;
            p.high_shelf_db = 0.0;
        }
    }

    fn motion_section(&mut self, ui: &mut egui::Ui) {
        let narrow = self.narrow;
        let p = &mut self.settings.params;
        slider(
            ui,
            narrow,
            true,
            "stereo width",
            Slider::new(&mut p.width, 0.0..=1.0),
        )
        .on_hover_text("0 = mono, 1 = independent noise per ear");
        slider(
            ui,
            narrow,
            true,
            "waves depth",
            Slider::new(&mut p.waves_depth, 0.0..=1.0),
        )
        .on_hover_text("Slow swells in level (and low-pass cutoff, if enabled)");
        slider(
            ui,
            narrow,
            p.waves_depth > 0.0,
            "wave period",
            Slider::new(&mut p.waves_period_s, 2.0..=40.0).suffix(" s"),
        );
        slider(
            ui,
            narrow,
            p.lp_on,
            "cutoff drift",
            Slider::new(&mut p.drift_octaves, 0.0..=2.0).suffix(" oct"),
        )
        .on_hover_text("Randomly wanders the low-pass cutoff");
        slider(
            ui,
            narrow,
            p.lp_on && p.drift_octaves > 0.0,
            "drift speed",
            Slider::new(&mut p.drift_rate_hz, 0.01..=2.0)
                .logarithmic(true)
                .suffix(" Hz"),
        );
        slider(
            ui,
            narrow,
            true,
            "crackle",
            Slider::new(&mut p.crackle_density, 0.0..=3000.0)
                .logarithmic(true)
                .suffix(" /s")
                .max_decimals(0),
        )
        .on_hover_text("Random clicks: sparse = fire/vinyl, dense = rain");
        slider(
            ui,
            narrow,
            p.crackle_density > 0.0,
            "crackle level",
            Slider::new(&mut p.crackle_level, 0.0..=1.0),
        );
    }
}

fn gain(db: &mut f64) -> Slider<'_> {
    Slider::new(db, -18.0..=18.0).suffix(" dB")
}

fn freq(hz: &mut f64, range: RangeInclusive<f64>) -> Slider<'_> {
    Slider::new(hz, range)
        .logarithmic(true)
        .suffix(" Hz")
        .max_decimals(0)
}

/// The controls of a high-pass or low-pass filter.
struct Filter<'a> {
    name: &'a str,
    on: &'a mut bool,
    hz: &'a mut f64,
    /// Butterworth order; each order adds 6 dB/octave.
    order: &'a mut u8,
}

impl Filter<'_> {
    fn show(self, ui: &mut egui::Ui, narrow: bool, range: RangeInclusive<f64>) {
        let steepness = |order: u8| format!("{} dB/oct", order as u32 * 6);
        ui.horizontal(|ui| {
            ui.checkbox(self.on, self.name);
            ui.add_enabled_ui(*self.on, |ui| {
                egui::ComboBox::from_id_salt(self.name)
                    .width(90.0)
                    .selected_text(steepness(*self.order))
                    .show_ui(ui, |ui| {
                        for order in [1u8, 2, 4, 8] {
                            ui.selectable_value(self.order, order, steepness(order));
                        }
                    });
            });
        });
        slider(ui, narrow, *self.on, "cutoff", freq(self.hz, range));
    }
}
