//! Everything that is kept between runs, and its file.

use crate::export::Format;
use crate::look::Look;
use crate::presets::{self, Preset};
use noicenoize_dsp::Params;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Stored as JSON. Fields missing from the file take their defaults, so
/// files written by older versions keep loading.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: Look,
    pub params: Params,
    /// The preset `params` came from, with a `*` appended once edited.
    pub preset_name: String,
    /// The user's own presets.
    pub presets: Vec<Preset>,
    pub export_minutes: f64,
    pub export_rate: u32,
    pub export_format: Format,
    pub export_loop: bool,
    /// Output device by name. `None` follows the system default.
    pub device: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            look: Look::default(),
            params: Params::default(),
            preset_name: presets::DEFAULT_NAME.into(),
            presets: Vec::new(),
            export_minutes: 60.0,
            export_rate: 48000,
            export_format: Format::Pcm24,
            export_loop: true,
            device: None,
        }
    }
}

impl Settings {
    /// A missing or unreadable file gives the defaults.
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Writes to a temporary file first, so a crash can't leave half a file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_round_trip() {
        let dir = std::env::temp_dir().join(format!("noicenoize-settings-{}", std::process::id()));
        let path = dir.join("nested").join("state.json");
        let settings = Settings {
            preset_name: "Mine".into(),
            presets: vec![Preset {
                name: "Mine".into(),
                params: Params {
                    color: 1.25,
                    ..Params::default()
                },
            }],
            device: Some("Headphones".into()),
            ..Settings::default()
        };
        settings.save(&path).unwrap();
        assert!(Settings::load(&path) == settings);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn partial_files_fill_in_defaults() {
        let s: Settings = serde_json::from_str(r#"{"export_rate": 96000}"#).unwrap();
        assert_eq!(s.export_rate, 96000);
        assert!(s.params == Params::default());
    }
}
