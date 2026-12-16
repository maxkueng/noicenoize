//! The noicenoize application, shared by every platform it runs on.
//!
//! A front end (`crates/desktop`, `crates/android`) describes its system
//! in a [`Platform`], builds a [`NoiseApp`] and hands it to eframe.
//!
//! - [`audio`]: the output stream and the state it shares with the interface
//! - [`export`]: rendering to WAV files in the background
//! - [`remote`]: playback control for things outside the interface
//! - [`presets`], [`settings`]: named sounds and what is kept between runs
//! - [`viz`]: spectrum, waterfall and stereo field
//! - [`ui`]: the controls and the frame loop

pub mod audio;
pub mod export;
pub mod platform;
pub mod presets;
pub mod remote;
pub mod settings;
pub mod ui;
pub mod viz;

pub use platform::Platform;
pub use remote::Remote;
pub use ui::NoiseApp;
