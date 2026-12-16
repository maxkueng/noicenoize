//! The interface: [`NoiseApp`] and its frame loop. The panels are in the
//! submodules, each adding its methods to `NoiseApp`.

mod controls;
mod export;
mod theme;
mod top_bar;
mod visuals;
mod widgets;

use crate::audio::{self, Audio, Shared};
use crate::presets::{self, Preset};
use crate::settings::Settings;
use crate::viz::Viz;
use crate::{Platform, Remote};
use eframe::egui;
use export::ExportPanel;
use noicenoize_dsp::{Params, color_name};
use std::sync::Arc;
use std::time::{Duration, Instant};
use top_bar::OutputPicker;

/// Narrower than this (a phone held upright), the controls go under the
/// visuals instead of beside them.
const NARROW_BELOW_WIDTH: f32 = 700.0;

pub struct NoiseApp {
    platform: Platform,
    settings: Settings,
    /// What the settings file holds, to know when to write it again.
    stored: Settings,

    shared: Arc<Shared>,
    audio: Result<Audio, String>,
    /// The parameters the audio thread has.
    published: Params,
    /// When the output stream was last reopened after it failed.
    stream_reopened: Option<Instant>,

    builtins: Vec<Preset>,
    viz: Viz,
    /// The window is narrow this frame. See [`NARROW_BELOW_WIDTH`].
    narrow: bool,
    controls_hidden: bool,
    sleep_choice: Option<u64>,
    new_preset_name: String,
    output: OutputPicker,
    export: ExportPanel,
}

impl NoiseApp {
    pub fn new(cc: &eframe::CreationContext<'_>, platform: Platform) -> Self {
        theme::apply(&cc.egui_ctx, platform.touch);
        let mut settings = platform
            .settings_file
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        let stored = settings.clone();

        let shared = Shared::new(settings.params);
        let mut output = OutputPicker::default();
        let mut audio = audio::start(shared.clone(), settings.device.as_deref());
        if let (Err(e), Some(_)) = (&audio, &settings.device) {
            output.note = Some(format!("{e}, using system default"));
            settings.device = None;
            audio = audio::start(shared.clone(), None);
        }
        if let Err(e) = &audio {
            log::error!("audio unavailable: {e}");
        }

        let mut app = Self {
            platform,
            published: settings.params,
            stream_reopened: None,
            settings,
            stored,
            shared,
            audio,
            builtins: presets::builtin(),
            viz: Viz::new(),
            narrow: false,
            controls_hidden: false,
            sleep_choice: None,
            new_preset_name: String::new(),
            output,
            export: ExportPanel::default(),
        };
        app.drop_stale_edit_mark();
        app.export.path = app.fresh_export_path();
        app
    }

    pub fn set_playing(&mut self, on: bool) {
        self.shared.set_playing(on);
        if !on {
            self.shared.set_sleep(None);
            self.sleep_choice = None;
        }
    }

    /// Playback control for use outside the interface.
    pub fn remote(&self, ctx: &egui::Context) -> Remote {
        Remote {
            shared: self.shared.clone(),
            ctx: ctx.clone(),
        }
    }

    /// Opens a new output stream when the old one failed, which is how
    /// systems report that its device is gone (headphones unplugged, say).
    /// At most every few seconds, in case the new stream fails right away too.
    fn reopen_lost_stream(&mut self) {
        let recently = self
            .stream_reopened
            .is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        if recently || !self.shared.take_stream_lost() {
            return;
        }
        self.stream_reopened = Some(Instant::now());
        // Close the old stream before opening the new one.
        self.audio = Err("reopening".into());
        self.audio = audio::start(self.shared.clone(), self.settings.device.as_deref())
            .or_else(|_| audio::start(self.shared.clone(), None));
    }

    fn sample_rate(&self) -> f64 {
        self.audio
            .as_ref()
            .map_or(48000.0, |a| a.sample_rate as f64)
    }

    /// The preset by the current name, built in or the user's.
    fn named_preset(&self, name: &str) -> Option<&Preset> {
        self.builtins
            .iter()
            .chain(&self.settings.presets)
            .find(|pr| pr.name == name)
    }

    /// Appends `*` to the preset name once the sound no longer matches it.
    fn mark_preset_edited(&mut self) {
        let name = &self.settings.preset_name;
        let edited = self
            .named_preset(name)
            .is_some_and(|pr| !pr.params.sounds_like(&self.settings.params));
        if edited && !name.ends_with('*') {
            self.settings.preset_name.push('*');
        }
    }

    /// Removes a `*` left by an edit that was since undone.
    fn drop_stale_edit_mark(&mut self) {
        let Some(base) = self.settings.preset_name.strip_suffix('*') else {
            return;
        };
        let restored = self
            .named_preset(base)
            .is_some_and(|pr| pr.params.sounds_like(&self.settings.params));
        if restored {
            self.settings.preset_name = base.to_string();
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.set_playing(!self.shared.playing());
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
        if self.controls_hidden {
            return;
        }
        let panel = if self.narrow {
            let height = ui.available_height();
            egui::Panel::bottom("controls_below")
                .default_size(0.55 * height)
                .min_size(0.25 * height)
                .max_size(0.8 * height)
        } else {
            egui::Panel::left("controls")
                .default_size(340.0)
                .min_size(280.0)
        };
        panel.resizable(true).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui));
        });
    }

    /// Sends edited parameters to the audio thread.
    fn publish_params(&mut self) {
        let params = self.settings.params;
        if params == self.published {
            return;
        }
        self.shared.publish(params);
        if !params.sounds_like(&self.published) {
            self.mark_preset_edited();
        }
        self.published = params;
    }

    /// Writes the settings file when something changed. Waits for the pointer
    /// to be released, so dragging a slider is one write and not hundreds.
    fn autosave(&mut self, ctx: &egui::Context) {
        if self.settings != self.stored && !ctx.egui_is_using_pointer() {
            self.save();
        }
    }

    fn save(&mut self) {
        let Some(path) = &self.platform.settings_file else {
            return;
        };
        if let Err(e) = self.settings.save(path) {
            log::error!("could not save {}: {e}", path.display());
        }
        // Also after a failure: retrying every frame would not help.
        self.stored = self.settings.clone();
    }
}

impl eframe::App for NoiseApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.narrow = ui.available_width() < NARROW_BELOW_WIDTH;
        self.shortcuts(&ctx);
        self.reopen_lost_stream();
        self.panels(ui);
        self.publish_params();

        let params = &self.settings.params;
        self.viz.update(&self.shared, params, self.sample_rate());
        let style = self.settings.look.style(params.color);
        let title = format!(
            "{} · {}",
            self.settings.preset_name,
            color_name(params.color)
        );
        egui::CentralPanel::default_margins().show(ui, |ui| self.viz.show(ui, style, &title));

        self.autosave(&ctx);
        let busy = self.shared.playing() || self.viz.active() || self.export.busy();
        ctx.request_repaint_after(Duration::from_millis(if busy { 33 } else { 500 }));
    }
}

impl Drop for NoiseApp {
    fn drop(&mut self) {
        if self.settings != self.stored {
            self.save();
        }
    }
}
