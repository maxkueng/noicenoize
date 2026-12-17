//! A running noicenoize without an interface: the sound, the settings and
//! the presets. Each platform's interface drives one of these.

use crate::audio::{self, Audio, Shared};
use crate::presets::{self, Preset};
use crate::settings::Settings;
use noicenoize_dsp::Params;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Session {
    /// What the interface shows and edits. Changes take effect at the next
    /// [`Session::tick`].
    pub settings: Settings,
    settings_file: Option<PathBuf>,
    /// What the settings file holds, to know when to write it again.
    stored: Settings,

    shared: Arc<Shared>,
    audio: Result<Audio, String>,
    /// The parameters the audio thread has.
    published: Params,
    /// When the output stream was last reopened after it failed.
    stream_reopened: Option<Instant>,
    output_note: Option<String>,

    builtins: Vec<Preset>,
}

impl Session {
    /// Loads the settings and opens the audio output. `settings_file: None`
    /// starts from the defaults and saves nothing.
    pub fn open(settings_file: Option<PathBuf>) -> Self {
        let mut settings = settings_file
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        let stored = settings.clone();

        let shared = Shared::new(settings.params);
        let mut output_note = None;
        let mut audio = audio::start(shared.clone(), settings.device.as_deref());
        if let (Err(e), Some(_)) = (&audio, &settings.device) {
            output_note = Some(format!("{e}, using system default"));
            settings.device = None;
            audio = audio::start(shared.clone(), None);
        }
        if let Err(e) = &audio {
            log::error!("audio unavailable: {e}");
        }

        let mut session = Self {
            published: settings.params,
            settings,
            settings_file,
            stored,
            shared,
            audio,
            stream_reopened: None,
            output_note,
            builtins: presets::builtin(),
        };
        session.drop_stale_edit_mark();
        session
    }

    /// Call regularly, a few times a second or more: sends edited parameters
    /// to the audio thread, reopens a lost output, and saves changed
    /// settings. Pass `save: false` while a change is still in progress
    /// (a slider being dragged), so it is one write and not hundreds.
    pub fn tick(&mut self, save: bool) {
        self.publish_params();
        self.reopen_lost_stream();
        if save && self.settings != self.stored {
            self.save();
        }
    }

    // --- Playback ---------------------------------------------------------

    /// The state shared with the audio thread, for the visuals to read.
    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    pub fn playing(&self) -> bool {
        self.shared.playing()
    }

    /// Stopping also cancels the sleep timer.
    pub fn set_playing(&mut self, on: bool) {
        self.shared.set_playing(on);
        if !on {
            self.shared.set_sleep(None);
        }
    }

    /// Starts playing, to fade out and stop after `minutes`. `None` cancels
    /// the timer and leaves playback as it is.
    pub fn set_sleep(&mut self, minutes: Option<u64>) {
        self.shared.set_sleep(minutes);
        if minutes.is_some() {
            self.shared.set_playing(true);
        }
    }

    /// Time left on the sleep timer, if one is running.
    pub fn sleep_remaining_ms(&self) -> Option<u64> {
        self.shared.sleep_remaining_ms()
    }

    // --- Output -----------------------------------------------------------

    /// The open output stream, or why there is none.
    pub fn audio(&self) -> Result<&Audio, &str> {
        self.audio.as_ref().map_err(String::as_str)
    }

    pub fn sample_rate(&self) -> f64 {
        self.audio
            .as_ref()
            .map_or(48000.0, |a| a.sample_rate as f64)
    }

    /// Something the user should know about the output, e.g. that the saved
    /// device is gone.
    pub fn output_note(&self) -> Option<&str> {
        self.output_note.as_deref()
    }

    /// `None` follows the system default.
    pub fn switch_output(&mut self, device: Option<String>) {
        // Close the old stream before opening the new one.
        self.audio = Err("switching".into());
        self.audio = audio::start(self.shared.clone(), device.as_deref());
        self.output_note = None;
        self.settings.device = device;
    }

    /// Opens a new output stream when the old one lost its device
    /// (headphones unplugged, say). At most every few seconds, in case the
    /// new stream fails right away too.
    fn reopen_lost_stream(&mut self) {
        let recently = self
            .stream_reopened
            .is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        if recently || !self.shared.take_stream_lost() {
            return;
        }
        self.stream_reopened = Some(Instant::now());
        self.audio = Err("reopening".into());
        self.audio = audio::start(self.shared.clone(), self.settings.device.as_deref())
            .or_else(|_| audio::start(self.shared.clone(), None));
    }

    // --- Presets ----------------------------------------------------------

    pub fn builtins(&self) -> &[Preset] {
        &self.builtins
    }

    /// Whether `preset` is the one playing, unedited.
    pub fn is_current(&self, preset: &Preset) -> bool {
        self.settings.preset_name == preset.name && self.settings.params.sounds_like(&preset.params)
    }

    /// Switches to a preset's sound. The volume stays where the user set it.
    pub fn load_preset(&mut self, preset: &Preset) {
        self.settings.params = Params {
            volume_db: self.settings.params.volume_db,
            ..preset.params
        };
        self.settings.preset_name = preset.name.clone();
    }

    /// Saves the current sound under `name`, replacing a preset of the
    /// user's with that name. Blank names are ignored.
    pub fn save_preset(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let preset = Preset {
            name: name.to_string(),
            params: self.settings.params,
        };
        match self.settings.presets.iter_mut().find(|p| p.name == name) {
            Some(existing) => *existing = preset,
            None => self.settings.presets.push(preset),
        }
        self.settings.preset_name = name.to_string();
    }

    /// Deletes the user's preset called `name`.
    pub fn delete_preset(&mut self, name: &str) {
        self.settings.presets.retain(|p| p.name != name);
    }

    /// The preset by this name, built in or the user's.
    pub fn preset(&self, name: &str) -> Option<&Preset> {
        self.builtins
            .iter()
            .chain(&self.settings.presets)
            .find(|pr| pr.name == name)
    }

    /// Appends `*` to the preset name once the sound no longer matches it.
    fn mark_preset_edited(&mut self) {
        let name = &self.settings.preset_name;
        let edited = self
            .preset(name)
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
            .preset(base)
            .is_some_and(|pr| pr.params.sounds_like(&self.settings.params));
        if restored {
            self.settings.preset_name = base.to_string();
        }
    }

    // --- Settings ---------------------------------------------------------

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

    fn save(&mut self) {
        let Some(path) = &self.settings_file else {
            return;
        };
        if let Err(e) = self.settings.save(path) {
            log::error!("could not save {}: {e}", path.display());
        }
        // Also after a failure: retrying at every tick would not help.
        self.stored = self.settings.clone();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.settings != self.stored {
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Works without a sound card: the session just has no output then.
    fn session() -> Session {
        Session::open(None)
    }

    #[test]
    fn loading_a_preset_keeps_the_volume() {
        let mut s = session();
        s.settings.params.volume_db = -20.0;
        let pink = s
            .builtins()
            .iter()
            .find(|p| p.name == "Pink")
            .unwrap()
            .clone();
        s.load_preset(&pink);
        assert_eq!(s.settings.params.volume_db, -20.0);
        assert_eq!(s.settings.params.color, 1.0);
        assert!(s.is_current(&pink));
    }

    #[test]
    fn editing_marks_the_preset_and_undoing_does_not_double_mark() {
        let mut s = session();
        s.settings.params.color = 1.5;
        s.tick(false);
        assert_eq!(
            s.settings.preset_name,
            format!("{}*", presets::DEFAULT_NAME)
        );
        s.settings.params.color = 1.6;
        s.tick(false);
        assert_eq!(
            s.settings.preset_name,
            format!("{}*", presets::DEFAULT_NAME)
        );
    }

    #[test]
    fn volume_alone_is_not_an_edit() {
        let mut s = session();
        s.settings.params.volume_db = -30.0;
        s.tick(false);
        assert_eq!(s.settings.preset_name, presets::DEFAULT_NAME);
    }

    #[test]
    fn saving_and_deleting_presets() {
        let mut s = session();
        s.settings.params.color = 0.5;
        s.save_preset("  Mine ");
        s.settings.params.color = 0.7;
        s.save_preset("Mine");
        s.save_preset("   ");
        assert_eq!(s.settings.presets.len(), 1);
        assert_eq!(s.settings.presets[0].params.color, 0.7);
        assert_eq!(s.settings.preset_name, "Mine");
        s.delete_preset("Mine");
        assert!(s.settings.presets.is_empty());
    }

    #[test]
    fn stopping_cancels_the_sleep_timer() {
        let mut s = session();
        s.set_sleep(Some(15));
        assert!(s.playing() && s.sleep_remaining_ms().is_some());
        s.set_playing(false);
        assert!(s.sleep_remaining_ms().is_none());
    }
}
