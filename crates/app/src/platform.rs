//! What differs between the systems noicenoize runs on.

use std::path::PathBuf;

/// Filled in by each front end and handed to [`crate::NoiseApp::new`].
pub struct Platform {
    /// Where settings and the user's presets are kept. `None`: nothing is saved.
    pub settings_file: Option<PathBuf>,
    /// The folder that exported WAV files go to unless the user picks another.
    pub export_dir: PathBuf,
    /// Offer a choice of audio outputs. Off where the system routes audio itself.
    pub output_picker: bool,
    /// Operated by finger: larger controls and text.
    pub touch: bool,
}
