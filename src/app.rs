use eframe::egui;

// Main application state. Grows with each stage.
pub struct LibraryApp {}

impl LibraryApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {}
    }
}

impl eframe::App for LibraryApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Disc Library");
            ui.label("Stage 0: empty window.");
        });
    }
}
