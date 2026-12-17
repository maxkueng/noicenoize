//! The "Export WAV" section.

use crate::app::NoiseApp;
use eframe::egui::{self, Color32};
use noicenoize_core::export::{self, Format, Job};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

#[derive(Default)]
pub struct ExportPanel {
    pub path: String,
    job: Option<Arc<Job>>,
    /// How the last export ended: the file written, or what went wrong.
    outcome: Option<Result<String, String>>,
}

impl ExportPanel {
    /// An export is running or its outcome hasn't been shown yet.
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
}

impl NoiseApp {
    /// A path in the export folder that no earlier export has used.
    pub fn fresh_export_path(&self) -> String {
        let name = export::file_name(
            &self.session.settings.preset_name,
            self.session.settings.export_minutes,
        );
        self.export_dir.join(name).to_string_lossy().into_owned()
    }

    fn export_request(&self) -> export::Request {
        export::Request {
            params: self.session.settings.params,
            sample_rate: self.session.settings.export_rate,
            seconds: self.session.settings.export_minutes * 60.0,
            format: self.session.settings.export_format,
            seamless_loop: self.session.settings.export_loop,
            path: PathBuf::from(&self.export.path),
        }
    }

    pub fn export_section(&mut self, ui: &mut egui::Ui) {
        let running = self
            .export
            .job
            .as_ref()
            .is_some_and(|j| j.result.lock().unwrap().is_none());
        ui.add_enabled_ui(!running, |ui| self.export_form(ui));

        if let Some(job) = &self.export.job {
            if running {
                ui.horizontal(|ui| {
                    let done = job.progress.load(Ordering::Relaxed) as f32 / 1000.0;
                    ui.add(
                        egui::ProgressBar::new(done)
                            .show_percentage()
                            .desired_width(200.0),
                    );
                    if ui.small_button("Cancel").clicked() {
                        job.cancel.store(true, Ordering::Relaxed);
                    }
                });
            } else if let Some(result) = job.result.lock().unwrap().take() {
                self.export.outcome = Some(result.map(|p| p.display().to_string()));
            }
        }
        if !running && self.export.job.is_some() && self.export.outcome.is_some() {
            self.export.job = None;
            self.export.path = self.fresh_export_path();
        }
        match &self.export.outcome {
            Some(Ok(path)) => {
                ui.label(format!("Wrote {path}"));
            }
            Some(Err(e)) => {
                ui.colored_label(Color32::LIGHT_RED, format!("Export failed: {e}"));
            }
            None => {}
        }
    }

    fn export_form(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.session.settings;
        egui::Grid::new("export")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Length");
                ui.add(
                    egui::DragValue::new(&mut s.export_minutes)
                        .range(0.1..=720.0)
                        .speed(1.0)
                        .suffix(" min"),
                );
                ui.end_row();
                ui.label("Rate");
                egui::ComboBox::from_id_salt("rate")
                    .selected_text(format!("{} Hz", s.export_rate))
                    .show_ui(ui, |ui| {
                        for r in [44100, 48000, 96000] {
                            ui.selectable_value(&mut s.export_rate, r, format!("{r} Hz"));
                        }
                    });
                ui.end_row();
                ui.label("Format");
                egui::ComboBox::from_id_salt("fmt")
                    .selected_text(s.export_format.label())
                    .show_ui(ui, |ui| {
                        for f in Format::ALL {
                            ui.selectable_value(&mut s.export_format, f, f.label());
                        }
                    });
                ui.end_row();
            });
        ui.checkbox(&mut s.export_loop, "Seamless loop (crossfaded ends)");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.export.path).desired_width(240.0));
            if ui
                .small_button("⟳")
                .on_hover_text("New file name")
                .clicked()
            {
                self.export.path = self.fresh_export_path();
            }
        });
        ui.weak(format!("≈ {:.0} MB", self.export_request().megabytes()));
        if ui.button("Export").clicked() {
            if Path::new(&self.export.path).exists() {
                self.export.path = self.fresh_export_path();
            }
            self.export.outcome = None;
            self.export.job = Some(export::spawn(self.export_request()));
        }
    }
}
