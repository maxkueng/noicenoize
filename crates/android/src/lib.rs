//! noicenoize for Android.
//!
//! This builds into `libnoicenoize_android.so`. The Gradle project in
//! `android/` packages it into the APK, and its `MainActivity` (a
//! `GameActivity`) loads it and calls [`android_main`] on a thread of its own.

#![cfg(target_os = "android")]

use noicenoize_app::{NoiseApp, Platform};
use std::path::PathBuf;
use winit::platform::android::activity::AndroidApp;

#[unsafe(no_mangle)]
fn android_main(android: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("noicenoize")
            .with_max_level(log::LevelFilter::Info),
    );

    let platform = platform(&android);
    let options = eframe::NativeOptions {
        android_app: Some(android),
        ..Default::default()
    };
    let run = eframe::run_native(
        "noicenoize",
        options,
        Box::new(move |cc| Ok(Box::new(NoiseApp::new(cc, platform)))),
    );
    if let Err(e) = run {
        log::error!("noicenoize stopped: {e}");
    }
}

/// Settings in the app's private storage. Exports in its folder on shared
/// storage (`Android/data/<package>/files/exports`), which needs no permission.
fn platform(android: &AndroidApp) -> Platform {
    let private = android.internal_data_path();
    let exports = android
        .external_data_path()
        .or_else(|| private.clone())
        .unwrap_or_else(|| PathBuf::from("."));
    Platform {
        settings_file: private.map(|dir| dir.join("state.json")),
        export_dir: exports.join("exports"),
        // Android routes audio itself: speaker, headphones, Bluetooth.
        output_picker: false,
        touch: true,
    }
}
