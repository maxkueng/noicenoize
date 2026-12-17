//! noicenoize for Android: the native half.
//!
//! The interface is Kotlin, in `android/`. This library is the sound under
//! it: a [`noicenoize_core::Session`] that the Kotlin side drives with the
//! requests in [`bridge`]. The session belongs to the process, not to the
//! activity, so the sound carries on when the interface is closed.
//!
//! [`bridge`] is plain Rust and is tested on any system. Only [`jni`], which
//! hands it to Kotlin, is Android code.

pub mod bridge;
#[cfg(target_os = "android")]
mod jni;
