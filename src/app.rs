use std::path::Path;
use std::sync::mpsc::{self, TryRecvError};
use std::thread;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, FontId, Layout, RichText, Sense, Stroke, Vec2};

use crate::config;
use crate::covers;
use crate::db::Database;
use crate::form::{format_price, formats_for, Form};
use crate::models::{Category, Item, ItemData, Status};

// Palette: pure black background (OLED), muted accents.
const GREEN: Color32 = Color32::from_rgb(95, 170, 125);
const RED: Color32 = Color32::from_rgb(196, 98, 98);
const GOLD: Color32 = Color32::from_rgb(214, 182, 96);
const ACCENT: Color32 = Color32::from_rgb(110, 140, 190);
const TEXT_DIM: Color32 = Color32::from_gray(150);
const ROW_FILL: Color32 = Color32::from_gray(10);
const ROW_STROKE: Color32 = Color32::from_gray(38);

// Row geometry. Covers are big on purpose.
const COVER_H: f32 = 190.0;
const MOVIE_COVER_W: f32 = 127.0;
const STATUS_W: f32 = 200.0;
/// Where the status badge is centered, as a share of the row width. Price sits at the right edge.
const STATUS_CENTER: f32 = 0.40;
const MIN_INFO_W: f32 = 220.0;
const MIN_PRICE_W: f32 = 140.0;
const GAP: f32 = 18.0;
const ROW_MARGIN: f32 = 10.0;
// Grid card cover sizes.
const GRID_MUSIC: Vec2 = Vec2::new(200.0, 200.0);
const GRID_MOVIE: Vec2 = Vec2::new(170.0, 255.0);

/// One-pixel outline. The explicit f32 avoids the float literal fallback warning.
fn outline(color: Color32) -> Stroke {
    Stroke::new(1.0_f32, color)
}

#[derive(Clone, Copy, PartialEq)]
enum ViewMode {
    List,
    Grid,
}

#[derive(Clone, Copy, PartialEq)]
enum StatusFilter {
    All,
    Owned,
    Wishlist,
}

impl StatusFilter {
    fn to_status(self) -> Option<Status> {
        match self {
            StatusFilter::All => None,
            StatusFilter::Owned => Some(Status::Owned),
            StatusFilter::Wishlist => Some(Status::Wishlist),
        }
    }
}

enum FormAction {
    None,
    Save,
    Cancel,
    Delete,
}

/// An item plus its ready-to-use cover URI (only if the file exists).
struct Row {
    item: Item,
    cover_uri: Option<String>,
}

/// A save waiting for a cover download that runs in a background thread.
struct Pending {
    rx: mpsc::Receiver<Result<String, String>>,
    data: ItemData,
}

pub struct LibraryApp {
    db: Option<Database>,
    rows: Vec<Row>,
    tab: Category,
    filter: StatusFilter,
    view: ViewMode,
    form: Option<Form>,
    pending: Option<Pending>,
    error: Option<String>,
}

impl LibraryApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(oled_visuals());
        cc.egui_ctx.style_mut(|style| {
            // Larger default text; egui's stock sizes are tiny on big monitors.
            style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(16.0));
            style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(16.0));
            style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(13.0));
        });

        let (db, error) = match Database::open(&config::db_path()) {
            Ok(db) => (Some(db), None),
            Err(e) => (None, Some(format!("Cannot open database: {e}"))),
        };
        let mut app = Self {
            db,
            rows: Vec::new(),
            tab: Category::Music,
            filter: StatusFilter::All,
            view: ViewMode::List,
            form: None,
            pending: None,
            error,
        };
        app.reload();
        app
    }

    fn reload(&mut self) {
        let Some(db) = &self.db else { return };
        match db.list(Some(self.tab), self.filter.to_status()) {
            Ok(items) => {
                self.rows = items
                    .into_iter()
                    .map(|item| {
                        let cover_uri = item
                            .data
                            .cover_path
                            .as_deref()
                            .map(config::resolve_cover)
                            .filter(|p| Path::new(p).is_file())
                            .map(|p| format!("file://{}", p.display()));
                        Row { item, cover_uri }
                    })
                    .collect();
            }
            Err(e) => self.error = Some(format!("Cannot load items: {e}")),
        }
    }

    fn tabs_ui(&mut self, ui: &mut egui::Ui) {
        let mut new_tab = self.tab;
        ui.columns(2, |cols| {
            let tabs = [(Category::Music, "CD"), (Category::Movie, "DVD / BLU-RAY")];
            for (i, (cat, label)) in tabs.into_iter().enumerate() {
                let ui = &mut cols[i];
                let selected = self.tab == cat;
                let text = RichText::new(label)
                    .size(18.0)
                    .strong()
                    .color(if selected { Color32::WHITE } else { TEXT_DIM });
                let btn = egui::Button::new(text)
                    .fill(if selected { Color32::from_gray(26) } else { Color32::BLACK })
                    .stroke(outline(if selected { ACCENT } else { ROW_STROKE }));
                if ui.add_sized([ui.available_width(), 46.0], btn).clicked() {
                    new_tab = cat;
                }
            }
        });
        let busy = self.form.as_ref().is_some_and(|f| f.busy);
        if new_tab != self.tab && !busy {
            self.tab = new_tab;
            self.form = None;
            self.reload();
        }
    }

    fn toolbar_ui(&mut self, ui: &mut egui::Ui) {
        let prev = self.filter;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.filter, StatusFilter::All, "All");
            ui.selectable_value(&mut self.filter, StatusFilter::Owned, "Owned");
            ui.selectable_value(&mut self.filter, StatusFilter::Wishlist, "Wishlist");
            ui.label(RichText::new(format!("{} items", self.rows.len())).color(TEXT_DIM));
            ui.separator();
            ui.selectable_value(&mut self.view, ViewMode::List, "List");
            ui.selectable_value(&mut self.view, ViewMode::Grid, "Grid");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let add = egui::Button::new(RichText::new("+ Add").size(16.0));
                if ui.add(add).clicked() {
                    self.form = Some(Form::new(self.tab));
                }
            });
        });
        if self.filter != prev {
            self.reload();
        }
    }

    fn list_ui(&mut self, ui: &mut egui::Ui) {
        let list_cover = match self.tab {
            Category::Music => Vec2::splat(COVER_H),
            Category::Movie => Vec2::new(MOVIE_COVER_W, COVER_H),
        };
        let grid_cover = match self.tab {
            Category::Music => GRID_MUSIC,
            Category::Movie => GRID_MOVIE,
        };
        let view = self.view;
        let mut open: Option<i64> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.rows.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Nothing here yet. Press + Add.").size(16.0).color(TEXT_DIM));
                });
            }
            match view {
                ViewMode::List => {
                    for row in &self.rows {
                        if row_ui(ui, row, list_cover) {
                            open = Some(row.item.id);
                        }
                    }
                }
                ViewMode::Grid => {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(12.0);
                        for row in &self.rows {
                            if card_ui(ui, row, grid_cover) {
                                open = Some(row.item.id);
                            }
                        }
                    });
                }
            }
        });
        if let Some(id) = open {
            if let Some(r) = self.rows.iter().find(|r| r.item.id == id) {
                self.form = Some(Form::from_item(&r.item));
            }
        }
    }

    fn form_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.form.take() else { return };
        let mut action = FormAction::None;
        let title = if form.id.is_some() { "Edit item" } else { "Add item" };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                action = form_ui(ui, &mut form);
            });

        match action {
            FormAction::None => self.form = Some(form),
            FormAction::Cancel => {}
            FormAction::Save => match form.to_data() {
                Err(e) => {
                    form.error = Some(e);
                    self.form = Some(form);
                }
                Ok(data) => self.begin_save(form, data),
            },
            FormAction::Delete => {
                if let (Some(db), Some(id)) = (&self.db, form.id) {
                    match db.delete(id) {
                        Ok(()) => {
                            if let Some(old) = &form.original_cover {
                                covers::remove_cached(old);
                            }
                        }
                        Err(e) => self.error = Some(format!("Cannot delete: {e}")),
                    }
                }
                self.reload();
            }
        }
    }

    /// Handles the cover (download, copy into the cache or keep) and then stores the item.
    fn begin_save(&mut self, mut form: Form, mut data: ItemData) {
        match data.cover_path.clone() {
            Some(c) if covers::is_url(&c) => {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    let _ = tx.send(covers::download(&c));
                });
                form.busy = true;
                form.error = None;
                self.pending = Some(Pending { rx, data });
                self.form = Some(form);
            }
            Some(c) if !covers::is_cached(&c) => match covers::import_file(Path::new(&c)) {
                Ok(rel) => {
                    data.cover_path = Some(rel);
                    self.finish_save(form, data);
                }
                Err(e) => {
                    form.error = Some(e);
                    self.form = Some(form);
                }
            },
            _ => self.finish_save(form, data),
        }
    }

    /// Writes the item to the database and cleans up cover files that are no longer used.
    fn finish_save(&mut self, mut form: Form, data: ItemData) {
        let res = match (&self.db, form.id) {
            (Some(db), Some(id)) => db.update(id, &data),
            (Some(db), None) => db.insert(&data).map(|_| ()),
            (None, _) => Ok(()),
        };
        let cover_changed = data.cover_path != form.original_cover;
        match res {
            Ok(()) => {
                if cover_changed {
                    if let Some(old) = &form.original_cover {
                        covers::remove_cached(old);
                    }
                }
                self.reload();
            }
            Err(e) => {
                if cover_changed {
                    if let Some(new) = &data.cover_path {
                        covers::remove_cached(new);
                    }
                }
                form.busy = false;
                form.error = Some(e.to_string());
                self.form = Some(form);
            }
        }
    }

    /// Checks the background download once per frame.
    fn poll_pending(&mut self, ctx: &egui::Context) {
        let result = match &self.pending {
            Some(p) => p.rx.try_recv(),
            None => return,
        };
        match result {
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                if let Some(f) = &mut self.form {
                    f.busy = false;
                    f.error = Some("Download stopped unexpectedly".into());
                }
            }
            Ok(res) => {
                let Some(pending) = self.pending.take() else { return };
                let Some(mut form) = self.form.take() else {
                    // The form was closed meanwhile: drop the downloaded file.
                    if let Ok(rel) = &res {
                        covers::remove_cached(rel);
                    }
                    return;
                };
                match res {
                    Ok(rel) => {
                        let mut data = pending.data;
                        data.cover_path = Some(rel);
                        self.finish_save(form, data);
                    }
                    Err(e) => {
                        form.busy = false;
                        form.error = Some(e);
                        self.form = Some(form);
                    }
                }
            }
        }
    }
}

impl eframe::App for LibraryApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_pending(ctx);
        let panel = egui::Frame::new().fill(Color32::BLACK).inner_margin(16);
        egui::CentralPanel::default().frame(panel).show(ctx, |ui| {
            self.tabs_ui(ui);
            ui.add_space(10.0);
            self.toolbar_ui(ui);
            ui.add_space(10.0);
            if let Some(err) = &self.error {
                ui.colored_label(RED, err);
                ui.add_space(6.0);
            }
            self.list_ui(ui);
        });
        self.form_window(ctx);
    }
}

fn oled_visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::BLACK;
    v.extreme_bg_color = Color32::BLACK;
    v.faint_bg_color = Color32::from_gray(12);
    v.window_fill = Color32::from_gray(8);
    v.window_stroke = outline(Color32::from_gray(50));
    v.selection.bg_fill = Color32::from_rgb(55, 80, 120);
    v
}

/// Draws one list row. Returns true if the row was clicked.
fn row_ui(ui: &mut egui::Ui, row: &Row, cover: Vec2) -> bool {
    let d = &row.item.data;
    // Approximate inner width: frame margin and stroke on both sides.
    let inner_w = ui.available_width() - 2.0 * (ROW_MARGIN + 1.0);
    // Columns: cover | info | status (centered at STATUS_CENTER of the row) | price (right edge).
    let status_left = inner_w * STATUS_CENTER - STATUS_W / 2.0;
    let info_w = (status_left - cover.x - 2.0 * GAP).max(MIN_INFO_W);
    let price_w = (inner_w - cover.x - info_w - STATUS_W - 3.0 * GAP).max(MIN_PRICE_W);

    let frame = egui::Frame::new()
        .fill(ROW_FILL)
        .stroke(outline(ROW_STROKE))
        .corner_radius(10)
        .inner_margin(ROW_MARGIN as i8);
    let out = frame.show(ui, |ui| {
        ui.set_width(inner_w);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            cover_ui(ui, row, cover);

            // Title block.
            ui.allocate_ui_with_layout(Vec2::new(info_w, COVER_H), Layout::top_down(Align::LEFT), |ui| {
                ui.set_min_size(Vec2::new(info_w, COVER_H));
                ui.add_space((COVER_H - 100.0) / 2.0);
                ui.label(RichText::new(&d.title).size(28.0).strong().color(Color32::WHITE));
                if let Some(creator) = &d.creator {
                    ui.label(RichText::new(creator).size(20.0).color(Color32::from_gray(190)));
                }
                let mut meta: Vec<String> = Vec::new();
                if let Some(y) = d.year {
                    meta.push(y.to_string());
                }
                if let Some(l) = &d.label_or_studio {
                    meta.push(l.clone());
                }
                meta.push(d.format.as_str().to_string());
                ui.label(RichText::new(meta.join("  ·  ")).size(16.0).color(TEXT_DIM));
            });

            // Status badge.
            ui.allocate_ui_with_layout(Vec2::new(STATUS_W, COVER_H), Layout::top_down(Align::Center), |ui| {
                ui.set_min_size(Vec2::new(STATUS_W, COVER_H));
                ui.add_space((COVER_H - 40.0) / 2.0);
                let (text, color) = match d.status {
                    Status::Owned => ("Owned", GREEN),
                    Status::Wishlist => ("Wishlist", RED),
                };
                egui::Frame::new()
                    .fill(color.gamma_multiply(0.15))
                    .stroke(outline(color))
                    .corner_radius(16)
                    .inner_margin(egui::Margin::symmetric(20, 8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).size(18.0).strong().color(color));
                    });
            });

            // Price.
            ui.allocate_ui_with_layout(Vec2::new(price_w, COVER_H), Layout::top_down(Align::Max), |ui| {
                ui.set_min_size(Vec2::new(price_w, COVER_H));
                ui.add_space((COVER_H - 34.0) / 2.0);
                match d.price_minor {
                    Some(p) => ui.label(
                        RichText::new(format_price(p, d.currency.as_deref())).size(28.0).strong().color(GOLD),
                    ),
                    None => ui.label(RichText::new("—").size(28.0).color(TEXT_DIM)),
                };
            });
        });
    });

    let id = ui.id().with(("row", row.item.id));
    let clicked = ui
        .interact(out.response.rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked();
    ui.add_space(8.0);
    clicked
}

/// Draws one grid card. Returns true if the card was clicked.
fn card_ui(ui: &mut egui::Ui, row: &Row, cover: Vec2) -> bool {
    let d = &row.item.data;
    let frame = egui::Frame::new()
        .fill(ROW_FILL)
        .stroke(outline(ROW_STROKE))
        .corner_radius(10)
        .inner_margin(8);
    let out = frame.show(ui, |ui| {
        ui.set_width(cover.x);
        cover_ui(ui, row, cover);
        ui.add_space(6.0);
        let truncated = |text: RichText| egui::Label::new(text).wrap_mode(egui::TextWrapMode::Truncate);
        ui.add(truncated(RichText::new(&d.title).size(16.0).strong().color(Color32::WHITE)));
        let creator = d.creator.as_deref().unwrap_or("\u{A0}");
        ui.add(truncated(RichText::new(creator).size(13.0).color(Color32::from_gray(170))));
        ui.horizontal(|ui| {
            let (text, color) = match d.status {
                Status::Owned => ("Owned", GREEN),
                Status::Wishlist => ("Wishlist", RED),
            };
            ui.label(RichText::new(text).size(13.0).strong().color(color));
            if let Some(p) = d.price_minor {
                ui.label(RichText::new(format_price(p, d.currency.as_deref())).size(13.0).color(GOLD));
            }
        });
    });
    let id = ui.id().with(("card", row.item.id));
    ui.interact(out.response.rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Cover image, or a dark placeholder with the first letter of the title.
fn cover_ui(ui: &mut egui::Ui, row: &Row, size: Vec2) {
    match &row.cover_uri {
        Some(uri) => {
            ui.allocate_ui(size, |ui| {
                ui.set_min_size(size);
                ui.add(egui::Image::new(uri.as_str()).fit_to_exact_size(size));
            });
        }
        None => {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().rect_filled(rect, 6, Color32::from_gray(18));
            let initial = row.item.data.title.chars().next().map(|c| c.to_uppercase().to_string());
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                initial.unwrap_or_default(),
                FontId::proportional(56.0),
                Color32::from_gray(70),
            );
        }
    }
}

/// Form contents. Returns what the user asked for this frame.
fn form_ui(ui: &mut egui::Ui, f: &mut Form) -> FormAction {
    let music = f.category == Category::Music;
    let mut formats = formats_for(f.category);
    if !formats.contains(&f.format) {
        formats.push(f.format.clone()); // keep unknown formats editable
    }
    let current_format = f.format.as_str().to_string();

    let busy = f.busy;
    ui.add_enabled_ui(!busy, |ui| {
    egui::Grid::new("item_form").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
        ui.label("Title");
        ui.add(egui::TextEdit::singleline(&mut f.title).desired_width(340.0));
        ui.end_row();

        ui.label(if music { "Artist" } else { "Director" });
        ui.add(egui::TextEdit::singleline(&mut f.creator).desired_width(340.0));
        ui.end_row();

        ui.label("Year");
        ui.add(egui::TextEdit::singleline(&mut f.year).desired_width(80.0));
        ui.end_row();

        ui.label(if music { "Label" } else { "Studio" });
        ui.add(egui::TextEdit::singleline(&mut f.label_or_studio).desired_width(340.0));
        ui.end_row();

        ui.label("Format");
        egui::ComboBox::from_id_salt("format").selected_text(current_format).show_ui(ui, |ui| {
            for opt in &formats {
                ui.selectable_value(&mut f.format, opt.clone(), opt.as_str());
            }
        });
        ui.end_row();

        ui.label("Status");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut f.status, Status::Owned, "Owned");
            ui.selectable_value(&mut f.status, Status::Wishlist, "Wishlist");
        });
        ui.end_row();

        ui.label("Price");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut f.price).hint_text("12.99").desired_width(90.0));
            ui.add(egui::TextEdit::singleline(&mut f.currency).hint_text("EUR").desired_width(50.0));
        });
        ui.end_row();

        ui.label("Store link");
        ui.add(egui::TextEdit::singleline(&mut f.url).desired_width(340.0));
        ui.end_row();

        ui.label("Cover");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut f.cover_path)
                    .hint_text("png/jpg file or http(s) link")
                    .desired_width(250.0),
            );
            if ui.button("Browse…").clicked() {
                let picked = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg"]).pick_file();
                if let Some(p) = picked {
                    f.cover_path = p.display().to_string();
                }
            }
        });
        ui.end_row();

        ui.label("Barcode");
        ui.add(egui::TextEdit::singleline(&mut f.barcode).desired_width(200.0));
        ui.end_row();

        ui.label("Notes");
        ui.add(egui::TextEdit::multiline(&mut f.notes).desired_rows(3).desired_width(340.0));
        ui.end_row();
    });
    });

    if let Some(e) = &f.error {
        ui.add_space(6.0);
        ui.colored_label(RED, e);
    }
    ui.add_space(10.0);

    if busy {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Downloading cover…");
        });
        return FormAction::None;
    }

    let mut action = FormAction::None;
    ui.horizontal(|ui| {
        if ui.button(RichText::new("Save").strong()).clicked() {
            action = FormAction::Save;
        }
        if ui.button("Cancel").clicked() {
            action = FormAction::Cancel;
        }
        if f.id.is_some() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if f.confirm_delete {
                    if ui.button(RichText::new("Yes, delete").color(RED)).clicked() {
                        action = FormAction::Delete;
                    }
                    if ui.button("No").clicked() {
                        f.confirm_delete = false;
                    }
                } else if ui.button(RichText::new("Delete").color(RED)).clicked() {
                    f.confirm_delete = true;
                }
            });
        }
    });
    action
}
