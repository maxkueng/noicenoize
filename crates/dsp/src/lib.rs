//! The noicenoize signal chain. No audio devices, files or UI in here:
//! [`Params`] describe a sound, [`Design`] turns them into filters and
//! predicts the spectrum, and [`Engine`] renders samples.
//!
//! The chain, in order: white noise per ear → color tilt → high-pass and
//! low-pass → EQ → loudness normalisation → stereo width → crackle →
//! swells and cutoff drift → volume → soft clipper. Everything runs in f64.

mod design;
mod engine;
mod filter;
mod params;
mod rng;

pub use design::{Design, TARGET_RMS};
pub use engine::Engine;
pub use params::{Params, color_name, db_to_gain};
pub use rng::{Rng, seed};
