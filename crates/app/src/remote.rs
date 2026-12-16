//! Playback control from outside the interface.

use crate::audio::Shared;
use eframe::egui;
use std::sync::Arc;

/// A handle a front end can give to whatever else controls playback on its
/// system, such as a notification with a stop button. Works from any thread.
#[derive(Clone)]
pub struct Remote {
    pub(crate) shared: Arc<Shared>,
    pub(crate) ctx: egui::Context,
}

impl Remote {
    /// Sound is playing or fading out. Turns false when the user stops
    /// playback and when the sleep timer runs out.
    pub fn playing(&self) -> bool {
        self.shared.playing()
    }

    pub fn stop(&self) {
        self.shared.set_playing(false);
        self.shared.set_sleep(None);
        self.ctx.request_repaint();
    }
}
