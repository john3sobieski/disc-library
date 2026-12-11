// Hide the console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod app;
mod backup;
mod chrome;
mod config;
mod covers;
mod db;
mod form;
mod i18n;
mod models;
mod query;
mod stats;
mod theme;

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_inner_size([1280.0, 840.0])
            .with_min_inner_size([900.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Disc Library",
        options,
        Box::new(|cc| Ok(Box::new(app::LibraryApp::new(cc)))),
    )
}
