mod app;
mod audio;
mod dsp;
mod export;
mod viz;

fn main() -> eframe::Result {
    let autoplay = std::env::args().any(|a| a == "--play");
    let screenshot = std::env::var_os("NOICENOIZE_SCREENSHOT").map(std::path::PathBuf::from);
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("noicenoize")
        .with_app_id("noicenoize")
        .with_inner_size([1120.0, 720.0])
        .with_min_inner_size([760.0, 480.0]);
    if screenshot.is_some() {
        viewport = viewport
            .with_inner_size([1280.0, 800.0])
            .with_resizable(false)
            .with_window_type(eframe::egui::X11WindowType::Dialog);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "noicenoize",
        options,
        Box::new(|cc| Ok(Box::new(app::NoiseApp::new(cc, autoplay, screenshot)))),
    )
}
