use std::path::Path;
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::api::musicbrainz::{self, Candidate};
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

// List row geometry. Covers are big on purpose.
const COVER_H: f32 = 190.0;
const MOVIE_COVER_W: f32 = 127.0;
/// Right-hand panel of a list row: price on top, status badge below, both centered.
const RIGHT_W: f32 = 240.0;
const MIN_INFO_W: f32 = 220.0;
const GAP: f32 = 18.0;
const ROW_MARGIN: f32 = 10.0;
// Grid geometry: the column count follows the window width, cards stretch to fill it.
const GRID_GAP: f32 = 14.0;
const GRID_PAD: f32 = 8.0;
const GRID_MIN_W_MUSIC: f32 = 210.0;
const GRID_MIN_W_MOVIE: f32 = 180.0;
/// Width of the add/edit form (also the width of the search results list).
const FORM_W: f32 = 540.0;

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
    Search,
    Pick(usize),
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

/// State of the online search in the add/edit form.
#[derive(Default)]
struct Lookup {
    rx: Option<mpsc::Receiver<Result<Vec<Candidate>, String>>>,
    results: Vec<Candidate>,
    /// Text under the search button; the flag marks an error.
    message: Option<(String, bool)>,
}

impl Lookup {
    fn searching(&self) -> bool {
        self.rx.is_some()
    }

    fn is_idle(&self) -> bool {
        self.rx.is_none() && self.results.is_empty() && self.message.is_none()
    }
}

pub struct LibraryApp {
    db: Option<Database>,
    rows: Vec<Row>,
    tab: Category,
    filter: StatusFilter,
    view: ViewMode,
    form: Option<Form>,
    pending: Option<Pending>,
    lookup: Lookup,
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
            lookup: Lookup::default(),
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

    /// Opens the form with a fresh search state.
    fn open_form(&mut self, form: Form) {
        self.lookup = Lookup::default();
        self.form = Some(form);
    }

    /// Starts a MusicBrainz search from the form's barcode, or title and artist.
    fn start_search(&mut self, form: &Form) {
        self.lookup.results.clear();
        match musicbrainz::build_query(&form.barcode, &form.title, &form.creator) {
            Err(e) => self.lookup.message = Some((e, true)),
            Ok(query) => {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    let _ = tx.send(musicbrainz::search(&query));
                });
                self.lookup.rx = Some(rx);
                self.lookup.message = None;
            }
        }
    }

    /// Checks the background search once per frame.
    fn poll_lookup(&mut self, ctx: &egui::Context) {
        let result = match &self.lookup.rx {
            Some(rx) => rx.try_recv(),
            None => return,
        };
        match result {
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(TryRecvError::Disconnected) => {
                self.lookup.rx = None;
                self.lookup.message = Some(("Search stopped unexpectedly".into(), true));
            }
            Ok(res) => {
                self.lookup.rx = None;
                match res {
                    Ok(list) if list.is_empty() => {
                        self.lookup.message = Some(("Nothing found. Check the spelling or try the barcode".into(), false));
                    }
                    Ok(list) => self.lookup.results = list,
                    Err(e) => self.lookup.message = Some((e, true)),
                }
            }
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
            self.lookup = Lookup::default();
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
                    self.open_form(Form::new(self.tab));
                }
            });
        });
        if self.filter != prev {
            self.reload();
        }
    }

    fn list_ui(&mut self, ui: &mut egui::Ui) {
        let tab = self.tab;
        let list_cover = match tab {
            Category::Music => Vec2::splat(COVER_H),
            Category::Movie => Vec2::new(MOVIE_COVER_W, COVER_H),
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
                    // Spare room for the scroll bar so the last column is never clipped.
                    let avail = (ui.available_width() - 16.0).max(GRID_MIN_W_MUSIC);
                    let min_w = if tab == Category::Music { GRID_MIN_W_MUSIC } else { GRID_MIN_W_MOVIE };
                    let cols = (((avail + GRID_GAP) / (min_w + GRID_GAP)).floor() as usize).max(1);
                    let card_w = ((avail - GRID_GAP * (cols - 1) as f32) / cols as f32).floor();
                    let cover_w = card_w - 2.0 * (GRID_PAD + 1.0);
                    let cover = match tab {
                        Category::Music => Vec2::splat(cover_w),
                        Category::Movie => Vec2::new(cover_w, (cover_w * 1.5).round()),
                    };
                    ui.spacing_mut().item_spacing = Vec2::splat(GRID_GAP);
                    for chunk in self.rows.chunks(cols) {
                        ui.horizontal(|ui| {
                            for row in chunk {
                                if card_ui(ui, row, cover) {
                                    open = Some(row.item.id);
                                }
                            }
                        });
                    }
                }
            }
        });
        if let Some(id) = open {
            if let Some(r) = self.rows.iter().find(|r| r.item.id == id) {
                let form = Form::from_item(&r.item);
                self.open_form(form);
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
                action = form_ui(ui, &mut form, &self.lookup);
            });

        match action {
            FormAction::None => self.form = Some(form),
            FormAction::Search => {
                self.start_search(&form);
                self.form = Some(form);
            }
            FormAction::Pick(i) => {
                if let Some(c) = self.lookup.results.get(i) {
                    form.apply_candidate(c);
                    self.lookup.results.clear();
                    self.lookup.message = Some(("Filled in. The cover is downloaded when you press Save.".into(), false));
                }
                self.form = Some(form);
            }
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
                        let from_archive = pending
                            .data
                            .cover_path
                            .as_deref()
                            .is_some_and(|u| u.starts_with("https://coverartarchive.org/"));
                        if e == covers::NOT_FOUND && from_archive {
                            // Many releases have no art there: save the item without a new cover.
                            let mut data = pending.data;
                            data.cover_path = form.original_cover.clone();
                            self.finish_save(form, data);
                        } else {
                            form.busy = false;
                            form.error = Some(e);
                            self.form = Some(form);
                        }
                    }
                }
            }
        }
    }
}

impl eframe::App for LibraryApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_pending(ctx);
        self.poll_lookup(ctx);
        if self.form.is_none() && !self.lookup.is_idle() {
            self.lookup = Lookup::default();
        }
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

fn status_style(status: Status) -> (&'static str, Color32) {
    match status {
        Status::Owned => ("Owned", GREEN),
        Status::Wishlist => ("Wishlist", RED),
    }
}

/// A rounded status badge. Measured first, so callers can place it exactly.
struct Pill {
    galley: Arc<egui::Galley>,
    size: Vec2,
    pad: Vec2,
    color: Color32,
}

impl Pill {
    fn new(ui: &egui::Ui, status: Status, font: f32, pad: Vec2) -> Self {
        let (text, color) = status_style(status);
        let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(font), color);
        let size = galley.size() + pad * 2.0;
        Self { galley, size, pad, color }
    }

    fn paint(&self, ui: &egui::Ui, top_left: Pos2) {
        let rect = Rect::from_min_size(top_left, self.size);
        let radius = egui::CornerRadius::same((self.size.y / 2.0) as u8);
        let painter = ui.painter();
        painter.rect(rect, radius, self.color.gamma_multiply(0.15), outline(self.color), egui::StrokeKind::Inside);
        painter.galley(top_left + self.pad, self.galley.clone(), self.color);
    }
}

/// Price text as a measured galley, or a dash when there is no price.
fn price_galley(ui: &egui::Ui, d: &ItemData, font: f32) -> (Arc<egui::Galley>, Color32) {
    let (text, color) = match d.price_minor {
        Some(p) => (format_price(p, d.currency.as_deref()), GOLD),
        None => ("\u{2014}".to_string(), TEXT_DIM),
    };
    (ui.painter().layout_no_wrap(text, FontId::proportional(font), color), color)
}

/// Right-hand panel of a list row: price, and the status badge under it, centered together.
fn right_panel_ui(ui: &mut egui::Ui, d: &ItemData) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(RIGHT_W, COVER_H), Sense::hover());
    let (price, price_color) = price_galley(ui, d, 30.0);
    let pill = Pill::new(ui, d.status, 17.0, Vec2::new(22.0, 7.0));
    let space = 14.0;
    let top = rect.center().y - (price.size().y + space + pill.size.y) / 2.0;
    let painter = ui.painter();
    // Thin divider between the info block and the panel.
    painter.vline(rect.left() - GAP / 2.0, (rect.top() + 14.0)..=(rect.bottom() - 14.0), outline(ROW_STROKE));
    painter.galley(Pos2::new(rect.center().x - price.size().x / 2.0, top), price.clone(), price_color);
    pill.paint(ui, Pos2::new(rect.center().x - pill.size.x / 2.0, top + price.size().y + space));
}

/// Draws one list row. Returns true if the row was clicked.
fn row_ui(ui: &mut egui::Ui, row: &Row, cover: Vec2) -> bool {
    let d = &row.item.data;
    // Approximate inner width: frame margin and stroke on both sides.
    let inner_w = ui.available_width() - 2.0 * (ROW_MARGIN + 1.0);
    // Columns: cover | info (takes what is left) | right panel (price + status).
    let info_w = (inner_w - cover.x - RIGHT_W - 2.0 * GAP).max(MIN_INFO_W);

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
                let line = |text: RichText| egui::Label::new(text).wrap_mode(egui::TextWrapMode::Truncate);
                ui.add(line(RichText::new(&d.title).size(28.0).strong().color(Color32::WHITE)));
                if let Some(creator) = &d.creator {
                    ui.add(line(RichText::new(creator).size(20.0).color(Color32::from_gray(190))));
                }
                let mut meta: Vec<String> = Vec::new();
                if let Some(y) = d.year {
                    meta.push(y.to_string());
                }
                if let Some(l) = &d.label_or_studio {
                    meta.push(l.clone());
                }
                meta.push(d.format.as_str().to_string());
                ui.add(line(RichText::new(meta.join("  \u{B7}  ")).size(16.0).color(TEXT_DIM)));
            });

            right_panel_ui(ui, d);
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

/// Draws one grid card. `cover` is the cover size, the card is that plus the padding.
/// Returns true if the card was clicked.
fn card_ui(ui: &mut egui::Ui, row: &Row, cover: Vec2) -> bool {
    let d = &row.item.data;
    let frame = egui::Frame::new()
        .fill(ROW_FILL)
        .stroke(outline(ROW_STROKE))
        .corner_radius(10)
        .inner_margin(GRID_PAD as i8);
    let out = frame.show(ui, |ui| {
        ui.set_width(cover.x);
        // The parent is a horizontal row; the card itself stacks its parts vertically.
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            cover_ui(ui, row, cover);
            ui.add_space(4.0);
            let line = |text: RichText| egui::Label::new(text).wrap_mode(egui::TextWrapMode::Truncate);
            ui.add(line(RichText::new(&d.title).size(16.0).strong().color(Color32::WHITE)));
            // A non-breaking space keeps the height equal when there is no artist.
            let creator = d.creator.as_deref().unwrap_or("\u{A0}");
            ui.add(line(RichText::new(creator).size(14.0).color(Color32::from_gray(170))));
            ui.add_space(4.0);

            // Status on the left, price on the right.
            let pill = Pill::new(ui, d.status, 13.0, Vec2::new(10.0, 3.0));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(cover.x, pill.size.y), Sense::hover());
            pill.paint(ui, rect.left_top());
            if d.price_minor.is_some() {
                let (price, color) = price_galley(ui, d, 15.0);
                let pos = Pos2::new(rect.right() - price.size().x, rect.center().y - price.size().y / 2.0);
                ui.painter().galley(pos, price, color);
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
                FontId::proportional((size.min_elem() * 0.3).clamp(24.0, 64.0)),
                Color32::from_gray(70),
            );
        }
    }
}

/// Form contents. Returns what the user asked for this frame.
fn form_ui(ui: &mut egui::Ui, f: &mut Form, lookup: &Lookup) -> FormAction {
    ui.set_min_width(FORM_W);
    let mut action = FormAction::None;
    let music = f.category == Category::Music;
    let mut formats = formats_for(f.category);
    if !formats.contains(&f.format) {
        formats.push(f.format.clone()); // keep unknown formats editable
    }
    let current_format = f.format.as_str().to_string();

    let busy = f.busy;
    ui.add_enabled_ui(!busy, |ui| {
    if music {
        search_ui(ui, lookup, &mut action);
        ui.add_space(6.0);
    }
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

/// "Find online" block at the top of the music form: button, status line and results.
fn search_ui(ui: &mut egui::Ui, lookup: &Lookup, action: &mut FormAction) {
    ui.horizontal(|ui| {
        let btn = egui::Button::new("Find online (MusicBrainz)");
        if ui.add_enabled(!lookup.searching(), btn).clicked() {
            *action = FormAction::Search;
        }
        if lookup.searching() {
            ui.spinner();
        }
        ui.label(RichText::new("Uses the Barcode, or Title + Artist").size(13.0).color(TEXT_DIM));
    });
    if let Some((text, is_error)) = &lookup.message {
        ui.add_space(2.0);
        ui.label(RichText::new(text).size(14.0).color(if *is_error { RED } else { TEXT_DIM }));
    }
    if lookup.results.is_empty() {
        return;
    }
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt("mb_results").max_height(240.0).show(ui, |ui| {
        for (i, c) in lookup.results.iter().enumerate() {
            egui::Frame::new()
                .fill(ROW_FILL)
                .stroke(outline(ROW_STROKE))
                .corner_radius(6)
                .inner_margin(6)
                .show(ui, |ui| {
                    ui.set_width(FORM_W - 2.0 * 7.0 - 14.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(FORM_W - 130.0);
                            let line = |text: RichText| egui::Label::new(text).wrap_mode(egui::TextWrapMode::Truncate);
                            let head = if c.artist.is_empty() { c.title.clone() } else { format!("{}  \u{2014}  {}", c.title, c.artist) };
                            ui.add(line(RichText::new(head).strong().color(Color32::WHITE)));
                            let mut parts: Vec<String> = Vec::new();
                            parts.extend(c.year.map(|y| y.to_string()));
                            parts.extend(c.label.clone());
                            if !c.formats.is_empty() {
                                parts.push(c.formats.clone());
                            }
                            parts.extend(c.country.clone());
                            parts.extend(c.barcode.clone());
                            ui.add(line(RichText::new(parts.join("  \u{B7}  ")).size(13.0).color(TEXT_DIM)));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Use").clicked() {
                                *action = FormAction::Pick(i);
                            }
                        });
                    });
                });
        }
    });
}
