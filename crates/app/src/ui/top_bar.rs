//! Transport, volume, sleep timer and output device.

use super::NoiseApp;
use super::widgets::fill_width;
use crate::audio;
use eframe::egui::{self, Color32, Slider, vec2};

const SLEEP_CHOICES: [(Option<u64>, &str); 8] = [
    (None, "Off"),
    (Some(15), "15 min"),
    (Some(30), "30 min"),
    (Some(60), "1 h"),
    (Some(120), "2 h"),
    (Some(240), "4 h"),
    (Some(480), "8 h"),
    (Some(600), "10 h"),
];

/// The output menu and what it needs to remember between frames.
#[derive(Default)]
pub(super) struct OutputPicker {
    names: Vec<String>,
    menu_open: bool,
    /// Shown next to the menu, e.g. when the saved device is gone.
    pub note: Option<String>,
}

impl NoiseApp {
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let picker = self.platform.output_picker;
        if self.narrow {
            ui.horizontal(|ui| self.transport(ui));
            ui.horizontal(|ui| self.volume(ui));
            if picker {
                ui.horizontal(|ui| self.output_picker(ui));
            }
            ui.horizontal_wrapped(|ui| {
                self.sleep_timer(ui);
                self.stream_status(ui);
            });
        } else {
            ui.horizontal(|ui| {
                self.transport(ui);
                ui.add_space(12.0);
                self.volume(ui);
                ui.add_space(12.0);
                self.sleep_timer(ui);
            });
            ui.horizontal(|ui| {
                if picker {
                    self.output_picker(ui);
                }
                self.stream_status(ui);
            });
        }
    }

    fn volume(&mut self, ui: &mut egui::Ui) {
        ui.label("Volume");
        if self.narrow {
            fill_width(ui);
        }
        ui.add(
            Slider::new(&mut self.settings.params.volume_db, -40.0..=12.0)
                .suffix(" dB")
                .max_decimals(1),
        );
    }

    /// The sample rate, or why there is no sound.
    fn stream_status(&self, ui: &mut egui::Ui) {
        match &self.audio {
            Ok(a) => {
                ui.weak(format!("{} Hz", a.sample_rate));
            }
            Err(e) => {
                ui.colored_label(
                    Color32::LIGHT_RED,
                    format!("No audio: {e} (export still works)"),
                );
            }
        }
        if let Some(note) = &self.output.note {
            ui.colored_label(Color32::from_rgb(230, 180, 90), note);
        }
    }

    fn transport(&mut self, ui: &mut egui::Ui) {
        let playing = self.shared.playing();
        let label = if playing { "⏹  Stop" } else { "▶  Play" };
        let button =
            egui::Button::new(egui::RichText::new(label).size(16.0)).min_size(vec2(96.0, 30.0));
        if ui.add(button).on_hover_text("Space").clicked() {
            self.set_playing(!playing);
        }
        let label = if self.controls_hidden {
            "Show controls"
        } else {
            "Hide controls"
        };
        if ui.button(label).on_hover_text("F").clicked() {
            self.controls_hidden = !self.controls_hidden;
        }
    }

    fn sleep_timer(&mut self, ui: &mut egui::Ui) {
        ui.label("Sleep");
        let current = SLEEP_CHOICES
            .iter()
            .find(|c| c.0 == self.sleep_choice)
            .map_or("Off", |c| c.1);
        let mut choice = self.sleep_choice;
        egui::ComboBox::from_id_salt("sleep")
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (v, name) in SLEEP_CHOICES {
                    ui.selectable_value(&mut choice, v, name);
                }
            });
        if choice != self.sleep_choice {
            self.sleep_choice = choice;
            self.shared.set_sleep(choice);
            if choice.is_some() {
                self.shared.set_playing(true);
            }
        }
        if let Some(ms) = self.shared.sleep_remaining_ms() {
            let s = ms / 1000;
            ui.label(format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60));
        } else if self.sleep_choice.is_some() {
            // The timer ran out and the audio thread stopped playback.
            self.sleep_choice = None;
        }
    }

    fn output_picker(&mut self, ui: &mut egui::Ui) {
        let current = match (&self.settings.device, &self.audio) {
            (Some(d), _) => d.clone(),
            (None, Ok(a)) => format!("Default: {}", a.device),
            (None, Err(_)) => "System default".into(),
        };
        let current = if current.chars().count() > 60 {
            format!("{}…", current.chars().take(59).collect::<String>())
        } else {
            current
        };
        let mut choice = self.settings.device.clone();
        ui.label("Output");
        let open = egui::ComboBox::from_id_salt("device")
            .selected_text(current)
            .width(320.0_f32.min(ui.available_width() - ui.spacing().item_spacing.x))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut choice, None, "System default");
                for d in &self.output.names {
                    ui.selectable_value(&mut choice, Some(d.clone()), d);
                }
            })
            .inner
            .is_some();
        if open && !self.output.menu_open {
            self.output.names = audio::output_devices();
        }
        self.output.menu_open = open;
        if choice != self.settings.device {
            self.switch_output(choice);
        }
    }

    fn switch_output(&mut self, device: Option<String>) {
        // Close the old stream before opening the new one.
        self.audio = Err("switching".into());
        self.audio = audio::start(self.shared.clone(), device.as_deref());
        self.output.note = None;
        self.settings.device = device;
    }
}
