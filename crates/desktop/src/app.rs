//! [`NoiseApp`] and its frame loop. The panels are in [`crate::ui`].

use crate::ui::export::ExportPanel;
use crate::ui::top_bar::OutputPicker;
use crate::viz::{Style, Viz};
use eframe::egui;
use noicenoize_core::Session;
use noicenoize_dsp::color_name;
use std::path::PathBuf;
use std::time::Duration;

pub struct NoiseApp {
    pub(crate) session: Session,
    pub(crate) viz: Viz,
    /// The folder that exported WAV files go to unless the user picks another.
    pub(crate) export_dir: PathBuf,
    pub(crate) controls_hidden: bool,
    /// The sleep timer's menu entry, in minutes.
    pub(crate) sleep_choice: Option<u64>,
    pub(crate) new_preset_name: String,
    pub(crate) output: OutputPicker,
    pub(crate) export: ExportPanel,
}

impl NoiseApp {
    /// `settings_file: None` starts from the defaults and saves nothing.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        settings_file: Option<PathBuf>,
        export_dir: PathBuf,
    ) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let mut app = Self {
            session: Session::open(settings_file),
            viz: Viz::default(),
            export_dir,
            controls_hidden: false,
            sleep_choice: None,
            new_preset_name: String::new(),
            output: OutputPicker::default(),
            export: ExportPanel::default(),
        };
        app.export.path = app.fresh_export_path();
        app
    }

    pub fn set_playing(&mut self, on: bool) {
        self.session.set_playing(on);
        if !on {
            self.sleep_choice = None;
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.set_playing(!self.session.playing());
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F)) {
            self.controls_hidden = !self.controls_hidden;
        }
    }

    fn panels(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(4.0);
            self.top_bar(ui);
            ui.add_space(4.0);
        });
        if !self.controls_hidden {
            egui::Panel::left("controls")
                .resizable(true)
                .default_size(340.0)
                .min_size(280.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui));
                });
        }
    }
}

impl eframe::App for NoiseApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.shortcuts(&ctx);
        self.panels(ui);
        // Save once the pointer is released, not all through a slider drag.
        self.session.tick(!ctx.egui_is_using_pointer());

        let settings = &self.session.settings;
        let params = &settings.params;
        self.viz
            .update(self.session.shared(), params, self.session.sample_rate());
        let style = Style::of(&settings.look, params.color);
        let title = format!("{} · {}", settings.preset_name, color_name(params.color));
        egui::CentralPanel::default_margins().show(ui, |ui| self.viz.show(ui, style, &title, None));

        let busy = self.session.playing() || self.viz.active() || self.export.busy();
        ctx.request_repaint_after(Duration::from_millis(if busy { 33 } else { 500 }));
    }
}
