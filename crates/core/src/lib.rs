//! Everything in noicenoize that is not interface, shared by every platform.
//!
//! An interface opens a [`Session`], shows and edits its settings, and
//! calls [`Session::tick`] regularly. For the visuals it feeds an
//! [`analysis::Analyzer`] and draws what that measures.
//!
//! - [`session`]: playback, presets and settings behind one type
//! - [`audio`]: the output stream and the state shared with its thread
//! - [`analysis`]: spectrum, waterfall and stereo field, as numbers
//! - [`export`]: rendering to WAV files in the background
//! - [`presets`], [`settings`], [`look`]: what is kept between runs

pub mod analysis;
pub mod audio;
pub mod export;
pub mod look;
pub mod presets;
pub mod session;
pub mod settings;

pub use session::Session;
