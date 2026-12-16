//! noicenoize for Android.
//!
//! This builds into `libnoicenoize_android.so`. The Gradle project in
//! `android/` packages it into the APK, and its `MainActivity` (a
//! `GameActivity`) loads it and calls [`android_main`] on a thread of its own.
//!
//! The Kotlin side also keeps a foreground service running while sound
//! plays, so Android lets it continue in the background. It learns what to
//! do through the functions in [`bridge`].

#![cfg(target_os = "android")]

mod bridge;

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
        Box::new(move |cc| {
            let app = NoiseApp::new(cc, platform);
            bridge::connect(app.remote(&cc.egui_ctx));
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = run {
        log::error!("noicenoize stopped: {e}");
    }

    // The activity is gone, and with it the app and its sound. Android would
    // keep the process for the next launch, but the window system can only
    // be set up once per process, so that launch needs a new one.
    bridge::disconnect();
    std::process::exit(0);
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
