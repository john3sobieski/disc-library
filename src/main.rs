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

/// Window icon from the embedded PNG. None if it cannot be decoded (the default icon is used then).
fn window_icon() -> Option<eframe::egui::IconData> {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png")).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(eframe::egui::IconData { rgba: img.into_raw(), width, height })
}

fn main() -> Result<(), eframe::Error> {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Stacklog")
        .with_decorations(false)
        .with_inner_size([1280.0, 840.0])
        .with_min_inner_size([900.0, 520.0]);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Stacklog",
        options,
        Box::new(|cc| Ok(Box::new(app::LibraryApp::new(cc)))),
    )
}
