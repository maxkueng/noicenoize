//! Live playback: the output stream, and the state it shares with the interface.

mod output;
mod shared;

pub use output::{Audio, output_devices, start};
pub use shared::{SCOPE_LEN, Shared};
