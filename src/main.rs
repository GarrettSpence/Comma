mod app;
mod audio;
mod config;
mod keyboard;
mod hexlander;

use app::CommaApp;

fn main() -> Result<(), eframe::Error> {
    let audio = audio::AudioEngine::new().expect("Failed to initialise audio output");
    let layout = keyboard::KeyboardLayout::new(32.0);
    let app = CommaApp::new(layout, audio);

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([960.0, 600.0])
            .with_title("Comma — Virtual Piano"),
        ..Default::default()
    };

    eframe::run_native(
        "Comma",
        native_options,
        Box::new(|_cc| Ok(Box::new(app))),
    )
}
