use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::api::musicbrainz::{self, Candidate};
use crate::api::{openlibrary, tmdb};
use crate::backup::{self, ExportReport, ImportPlan};
use crate::config;
use crate::covers;
use crate::db::Database;
use crate::form::{format_price, formats_for, Form};
use crate::models::{Category, Item, ItemData, Status};
use crate::query::{self, SortKey};
use crate::stats::{self, CategoryStats, Stats};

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
/// Movies and books have portrait covers.
const GRID_MIN_W_PORTRAIT: f32 = 180.0;
/// Width of the add/edit form (also the width of the search results list).
const FORM_W: f32 = 540.0;
/// Width of the "Money spent" window.
const STATS_W: f32 = 460.0;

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
    /// Show or hide the TMDB key field.
    ToggleKey,
    SaveKey,
    Save,
    Cancel,
    Delete,
}

/// An item plus its ready-to-use cover URI (only if the file exists).
#[derive(Clone)]
struct Row {
    item: Item,
    cover_uri: Option<String>,
}

/// A save waiting for a cover download that runs in a background thread.
/// A backup export or import running in a background thread.
enum BackupTask {
    Export { rx: mpsc::Receiver<Result<ExportReport, String>>, path: PathBuf },
    Import(mpsc::Receiver<Result<ImportPlan, String>>),
}

struct Pending {
    rx: mpsc::Receiver<Result<String, String>>,
    data: ItemData,
}

/// What a background search brings back.
enum Found {
    Music(Vec<Candidate>),
    Movies(Vec<tmdb::Candidate>),
    Books(Vec<openlibrary::Candidate>),
}

/// State of the online search in the add/edit form.
#[derive(Default)]
struct Lookup {
    rx: Option<mpsc::Receiver<Result<Found, String>>>,
    music: Vec<Candidate>,
    movies: Vec<tmdb::Candidate>,
    books: Vec<openlibrary::Candidate>,
    /// Text under the search button; the flag marks an error.
    message: Option<(String, bool)>,
    /// TMDB key field is open, with what has been typed so far.
    editing_key: bool,
    key_input: String,
}

impl Lookup {
    fn searching(&self) -> bool {
        self.rx.is_some()
    }

    fn has_results(&self) -> bool {
        !self.music.is_empty() || !self.movies.is_empty() || !self.books.is_empty()
    }

    fn clear_results(&mut self) {
        self.music.clear();
        self.movies.clear();
        self.books.clear();
    }

    fn is_idle(&self) -> bool {
        self.rx.is_none() && !self.has_results() && self.message.is_none() && !self.editing_key
    }

    /// One (headline, details) pair per result, for drawing.
    fn lines(&self) -> Vec<(String, String)> {
        let join = |parts: Vec<String>| parts.join("  \u{B7}  ");
        let mut out = Vec::new();
        for c in &self.music {
            let head = if c.artist.is_empty() { c.title.clone() } else { format!("{}  \u{2014}  {}", c.title, c.artist) };
            let mut parts: Vec<String> = Vec::new();
            parts.extend(c.year.map(|y| y.to_string()));
            parts.extend(c.label.clone());
            if !c.formats.is_empty() {
                parts.push(c.formats.clone());
            }
            parts.extend(c.country.clone());
            parts.extend(c.barcode.clone());
            out.push((head, join(parts)));
        }
        for c in &self.movies {
            let mut parts = vec![c.kind_label().to_string()];
            parts.extend(c.year.map(|y| y.to_string()));
            parts.extend(c.original_title.clone());
            out.push((c.title.clone(), join(parts)));
        }
        for c in &self.books {
            let head = if c.authors.is_empty() { c.title.clone() } else { format!("{}  \u{2014}  {}", c.title, c.authors) };
            let mut parts: Vec<String> = Vec::new();
            parts.extend(c.first_year.map(|y| format!("first published {y}")));
            parts.extend(c.isbn.clone().map(|i| format!("ISBN {i}")));
            out.push((head, join(parts)));
        }
        out
    }
}

pub struct LibraryApp {
    db: Option<Database>,
    /// Everything the current tab and status filter select, before search and sorting.
    all: Vec<Row>,
    /// `all` after search and sorting: what the list shows.
    rows: Vec<Row>,
    search: String,
    sort: SortKey,
    stats: Stats,
    stats_open: bool,
    tab: Category,
    filter: StatusFilter,
    view: ViewMode,
    form: Option<Form>,
    pending: Option<Pending>,
    lookup: Lookup,
    /// The user's TMDB key, kept in `settings.json` next to the exe.
    tmdb_key: Option<String>,
    backup: Option<BackupTask>,
    /// Result of the last backup action; the flag marks an error.
    notice: Option<(String, bool)>,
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
            all: Vec::new(),
            rows: Vec::new(),
            search: String::new(),
            sort: SortKey::default(),
            stats: Stats::default(),
            stats_open: false,
            tab: Category::Music,
            filter: StatusFilter::All,
            view: ViewMode::List,
            form: None,
            pending: None,
            lookup: Lookup::default(),
            tmdb_key: config::tmdb_key(),
            backup: None,
            notice: None,
            error,
        };
        app.reload();
        app
    }

    fn reload(&mut self) {
        let Some(db) = &self.db else { return };
        match db.list(Some(self.tab), self.filter.to_status()) {
            Ok(items) => {
                self.all = items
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
        // Totals cover the whole collection, whatever tab, filter or search is active.
        match db.list(None, None) {
            Ok(items) => self.stats = stats::compute(&items),
            Err(e) => self.error = Some(format!("Cannot load totals: {e}")),
        }
        self.apply_view();
    }

    /// Applies the search text and the sort order to the loaded items.
    fn apply_view(&mut self) {
        let mut rows: Vec<Row> =
            self.all.iter().filter(|r| query::matches(&r.item, &self.search)).cloned().collect();
        let key = self.sort;
        rows.sort_by(|a, b| query::compare(key, &a.item, &b.item));
        self.rows = rows;
    }

    fn count_text(&self) -> String {
        if self.rows.len() == self.all.len() {
            format!("{} items", self.rows.len())
        } else {
            format!("{} of {} items", self.rows.len(), self.all.len())
        }
    }

    /// Asks where to save, then writes the backup in a background thread.
    fn start_export(&mut self) {
        let Some(db) = &self.db else { return };
        let (items, now) = match (db.list(None, None), db.now_utc()) {
            (Ok(items), Ok(now)) => (items, now),
            (Err(e), _) | (_, Err(e)) => {
                self.notice = Some((format!("Cannot read the library: {e}"), true));
                return;
            }
        };
        let name = format!("disc-library-backup-{}.zip", &now[..10]);
        let Some(mut path) =
            rfd::FileDialog::new().set_file_name(name).add_filter("Backup (ZIP)", &["zip"]).save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("zip");
        }
        let (tx, rx) = mpsc::channel();
        let target = path.clone();
        thread::spawn(move || {
            let _ = tx.send(backup::export_to(&target, &items, &now, &config::resolve_cover));
        });
        self.notice = Some(("Saving the backup...".into(), false));
        self.backup = Some(BackupTask::Export { rx, path });
    }

    /// Asks which backup to read, then prepares the import in a background thread.
    fn start_import(&mut self) {
        let Some(db) = &self.db else { return };
        let existing = match db.list(None, None) {
            Ok(items) => items,
            Err(e) => {
                self.notice = Some((format!("Cannot read the library: {e}"), true));
                return;
            }
        };
        let Some(path) = rfd::FileDialog::new().add_filter("Backup (ZIP)", &["zip"]).pick_file() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(backup::plan_import(&path, &existing, &config::covers_dir()));
        });
        self.notice = Some(("Reading the backup...".into(), false));
        self.backup = Some(BackupTask::Import(rx));
    }

    /// Checks the background backup task once per frame and reports its result.
    fn poll_backup(&mut self, ctx: &egui::Context) {
        let polled = match &self.backup {
            Some(BackupTask::Export { rx, .. }) => rx.try_recv().map(|r| r.map(Done::Export)),
            Some(BackupTask::Import(rx)) => rx.try_recv().map(|r| r.map(Done::Import)),
            None => return,
        };
        let outcome = match polled {
            Err(TryRecvError::Empty) => return ctx.request_repaint_after(Duration::from_millis(100)),
            Err(TryRecvError::Disconnected) => Err("The backup stopped unexpectedly".to_string()),
            Ok(res) => res,
        };
        let task = self.backup.take();
        self.notice = Some(match (outcome, task) {
            (Err(e), _) => (e, true),
            (Ok(Done::Export(report)), Some(BackupTask::Export { path, .. })) => {
                (export_summary(&report, &path), report.covers_missing > 0)
            }
            (Ok(Done::Import(plan)), _) => {
                let res = match &self.db {
                    Some(db) => db.insert_many(&plan.new_items),
                    None => Ok(()),
                };
                match res {
                    Ok(()) => {
                        self.reload();
                        (import_summary(&plan), plan.invalid > 0 || plan.covers_missing > 0)
                    }
                    Err(e) => {
                        plan.discard_covers(&config::covers_dir());
                        (format!("Import failed, nothing was added: {e}"), true)
                    }
                }
            }
            (Ok(Done::Export(_)), _) => ("Backup finished".into(), false),
        });
    }

    /// Opens the form with a fresh search state.
    fn open_form(&mut self, form: Form) {
        self.lookup = Lookup::default();
        self.form = Some(form);
    }

    /// Starts a search from the form: MusicBrainz for music, TMDB for movies and series,
    /// Open Library for books.
    fn start_search(&mut self, form: &Form) {
        self.lookup.clear_results();
        self.lookup.message = None;
        let (tx, rx) = mpsc::channel();
        match form.category {
            Category::Music => match musicbrainz::build_query(&form.barcode, &form.title, &form.creator) {
                Err(e) => return self.lookup.message = Some((e, true)),
                Ok(query) => {
                    thread::spawn(move || {
                        let _ = tx.send(musicbrainz::search(&query).map(Found::Music));
                    });
                }
            },
            Category::Book => match openlibrary::build_query(&form.barcode, &form.title, &form.creator) {
                Err(e) => return self.lookup.message = Some((e, true)),
                Ok(query) => {
                    thread::spawn(move || {
                        let _ = tx.send(openlibrary::search(&query).map(Found::Books));
                    });
                }
            },
            Category::Movie => {
                let Some(key) = self.tmdb_key.clone() else {
                    self.lookup.editing_key = true;
                    return self.lookup.message = Some(("Enter your TMDB API key first".into(), true));
                };
                let title = form.title.clone();
                if title.trim().is_empty() {
                    return self.lookup.message = Some(("Fill in the Title first".into(), true));
                }
                thread::spawn(move || {
                    let _ = tx.send(tmdb::search(&key, &title).map(Found::Movies));
                });
            }
        }
        self.lookup.rx = Some(rx);
    }

    /// Validates and stores the TMDB key typed into the form.
    fn save_key(&mut self) {
        let key = self.lookup.key_input.trim().to_string();
        if !tmdb::is_valid_key(&key) {
            self.lookup.message = Some(("That does not look like a TMDB key (letters, digits, dots only)".into(), true));
            return;
        }
        match config::save_tmdb_key(&key) {
            Ok(()) => {
                self.tmdb_key = Some(key);
                self.lookup.key_input.clear();
                self.lookup.editing_key = false;
                self.lookup.message = Some(("Key saved. Press Find online.".into(), false));
            }
            Err(e) => self.lookup.message = Some((e, true)),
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
                    Ok(Found::Music(list)) => self.lookup.music = list,
                    Ok(Found::Movies(list)) => self.lookup.movies = list,
                    Ok(Found::Books(list)) => self.lookup.books = list,
                    Err(e) => self.lookup.message = Some((e, true)),
                }
                if !self.lookup.has_results() && self.lookup.message.is_none() {
                    self.lookup.message = Some(("Nothing found. Check the spelling".into(), false));
                }
            }
        }
    }

    fn tabs_ui(&mut self, ui: &mut egui::Ui) {
        let mut new_tab = self.tab;
        ui.columns(3, |cols| {
            let tabs = [(Category::Music, "CD"), (Category::Movie, "DVD / BLU-RAY"), (Category::Book, "BOOKS")];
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
        let (mut do_export, mut do_import) = (false, false);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.filter, StatusFilter::All, "All");
            ui.selectable_value(&mut self.filter, StatusFilter::Owned, "Owned");
            ui.selectable_value(&mut self.filter, StatusFilter::Wishlist, "Wishlist");
            ui.label(RichText::new(self.count_text()).color(TEXT_DIM));
            ui.separator();
            ui.selectable_value(&mut self.view, ViewMode::List, "List");
            ui.selectable_value(&mut self.view, ViewMode::Grid, "Grid");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let add = egui::Button::new(RichText::new("+ Add").size(16.0));
                if ui.add(add).clicked() {
                    self.open_form(Form::new(self.tab));
                }
                let spent = egui::Button::new(RichText::new("Spent").size(16.0));
                if ui.add(spent).on_hover_text("Money spent, per category").clicked() {
                    self.stats_open = !self.stats_open;
                }
                ui.add_enabled_ui(self.backup.is_none() && self.db.is_some(), |ui| {
                    ui.menu_button(RichText::new("Backup").size(16.0), |ui| {
                        if ui.button("Export backup...").clicked() {
                            ui.close_menu();
                            do_export = true;
                        }
                        if ui.button("Import backup...").clicked() {
                            ui.close_menu();
                            do_import = true;
                        }
                    });
                });
            });
        });
        if do_export {
            self.start_export();
        }
        if do_import {
            self.start_import();
        }
        ui.add_space(6.0);
        let (prev_search, prev_sort) = (self.search.clone(), self.sort);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search this tab").desired_width(320.0))
                .on_hover_text(
                    "Title, artist / director / author, label / studio / publisher, barcode / ISBN and notes. \
                     All words must match.",
                );
            if !self.search.is_empty() && ui.small_button("Clear").clicked() {
                self.search.clear();
            }
            ui.separator();
            ui.label(RichText::new("Sort").color(TEXT_DIM));
            egui::ComboBox::from_id_salt("sort").selected_text(self.sort.label()).show_ui(ui, |ui| {
                for key in SortKey::ALL {
                    ui.selectable_value(&mut self.sort, key, key.label());
                }
            });
        });
        if self.search != prev_search || self.sort != prev_sort {
            self.apply_view();
        }
        if self.filter != prev {
            self.reload();
        }
    }

    fn list_ui(&mut self, ui: &mut egui::Ui) {
        let tab = self.tab;
        let list_cover = match tab {
            Category::Music => Vec2::splat(COVER_H),
            Category::Movie | Category::Book => Vec2::new(MOVIE_COVER_W, COVER_H),
        };
        let view = self.view;
        let mut open: Option<i64> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.rows.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    let text = if self.all.is_empty() {
                        "Nothing here yet. Press + Add."
                    } else {
                        "No matches. Change or clear the search."
                    };
                    ui.label(RichText::new(text).size(16.0).color(TEXT_DIM));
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
                    let min_w = if tab == Category::Music { GRID_MIN_W_MUSIC } else { GRID_MIN_W_PORTRAIT };
                    let cols = (((avail + GRID_GAP) / (min_w + GRID_GAP)).floor() as usize).max(1);
                    let card_w = ((avail - GRID_GAP * (cols - 1) as f32) / cols as f32).floor();
                    let cover_w = card_w - 2.0 * (GRID_PAD + 1.0);
                    let cover = match tab {
                        Category::Music => Vec2::splat(cover_w),
                        Category::Movie | Category::Book => Vec2::new(cover_w, (cover_w * 1.5).round()),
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
                action = form_ui(ui, &mut form, &mut self.lookup, self.tmdb_key.is_some());
            });

        match action {
            FormAction::None => self.form = Some(form),
            FormAction::Search => {
                self.start_search(&form);
                self.form = Some(form);
            }
            FormAction::Pick(i) => {
                let picked = match form.category {
                    Category::Music => self.lookup.music.get(i).map(|c| form.apply_candidate(c)),
                    Category::Movie => self.lookup.movies.get(i).map(|c| form.apply_tmdb(c)),
                    Category::Book => self.lookup.books.get(i).map(|c| form.apply_openlibrary(c)),
                };
                if picked.is_some() {
                    self.lookup.clear_results();
                    let text = match form.category {
                        Category::Book => {
                            "Filled in. The year is the first publication year, check it against your edition. \
                             The cover is downloaded when you press Save."
                        }
                        _ => "Filled in. The cover is downloaded when you press Save.",
                    };
                    self.lookup.message = Some((text.into(), false));
                }
                self.form = Some(form);
            }
            FormAction::ToggleKey => {
                self.lookup.editing_key = !self.lookup.editing_key;
                self.form = Some(form);
            }
            FormAction::SaveKey => {
                self.save_key();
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

    /// The "Money spent" window: totals per category and for everything, one line per currency.
    fn stats_window(&mut self, ctx: &egui::Context) {
        if !self.stats_open {
            return;
        }
        let mut open = true;
        let mut close = false;
        egui::Window::new("Money spent")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(STATS_W);
                ui.spacing_mut().item_spacing.y = 8.0;
                let s = &self.stats;
                stats_block(ui, "Music", s.category(Category::Music));
                stats_block(ui, "Movies & series", s.category(Category::Movie));
                stats_block(ui, "Books", s.category(Category::Book));
                ui.separator();
                stats_block(ui, "All categories", &s.overall());
                ui.label(
                    RichText::new("Only items marked Owned count as spent. Currencies are never converted.")
                        .size(12.0)
                        .color(TEXT_DIM),
                );
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        self.stats_open = open && !close;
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
                        let url = pending.data.cover_path.as_deref().unwrap_or("");
                        let from_catalog = url.starts_with("https://coverartarchive.org/")
                            || url.starts_with("https://image.tmdb.org/")
                            || url.starts_with(openlibrary::COVERS_HOST);
                        // Open Library may answer a missing cover with a blank non-JPEG image
                        // instead of 404 (not documented either way), so that counts as a miss too.
                        let blank_placeholder = e == covers::NOT_SUPPORTED && url.starts_with(openlibrary::COVERS_HOST);
                        if (e == covers::NOT_FOUND || blank_placeholder) && from_catalog {
                            // A catalog may have no art for the item: save it without a new cover.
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
        self.poll_backup(ctx);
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
            let mut dismiss = false;
            if let Some((text, is_error)) = &self.notice {
                ui.horizontal(|ui| {
                    ui.colored_label(if *is_error { RED } else { TEXT_DIM }, text);
                    if self.backup.is_none() && ui.small_button("Dismiss").clicked() {
                        dismiss = true;
                    }
                });
                ui.add_space(6.0);
            }
            if dismiss {
                self.notice = None;
            }
            self.list_ui(ui);
        });
        self.form_window(ctx);
        self.stats_window(ctx);
    }
}

/// What a finished background backup task hands back.
enum Done {
    Export(ExportReport),
    Import(ImportPlan),
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn export_summary(r: &ExportReport, path: &Path) -> String {
    let mut text = format!(
        "Backup saved to {}: {}, {}.",
        path.display(),
        plural(r.items, "item", "items"),
        plural(r.covers, "cover", "covers"),
    );
    if r.covers_missing > 0 {
        text.push_str(&format!(" {} not included (file missing).", plural(r.covers_missing, "cover was", "covers were")));
    }
    text
}

fn import_summary(p: &ImportPlan) -> String {
    let mut parts = Vec::new();
    if p.new_items.is_empty() {
        parts.push("Nothing new to import.".to_string());
    } else {
        parts.push(format!("Imported {}.", plural(p.new_items.len(), "item", "items")));
    }
    if p.duplicates > 0 {
        parts.push(format!("{} already in the library, skipped.", plural(p.duplicates, "item was", "items were")));
    }
    if p.invalid > 0 {
        parts.push(format!("{} in the file could not be read, skipped.", plural(p.invalid, "entry", "entries")));
    }
    if p.covers_missing > 0 {
        parts.push(format!("{} could not be restored.", plural(p.covers_missing, "cover", "covers")));
    }
    parts.join(" ")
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

/// One block of the "Money spent" window: spent amounts (gold), item counts, wishlist total.
fn stats_block(ui: &mut egui::Ui, title: &str, c: &CategoryStats) {
    egui::Frame::new()
        .fill(ROW_FILL)
        .stroke(outline(ROW_STROKE))
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(STATS_W - 26.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(RichText::new(title).size(18.0).strong().color(Color32::WHITE));
            let spent = stats::lines(&c.spent);
            if spent.is_empty() {
                ui.label(RichText::new("\u{2014}").size(24.0).color(TEXT_DIM));
            }
            for line in spent {
                ui.label(RichText::new(line).size(24.0).strong().color(GOLD));
            }
            let mut owned = format!("{} owned", c.owned_count);
            if c.owned_unpriced > 0 {
                owned.push_str(&format!(", {} without a price (not counted)", c.owned_unpriced));
            }
            ui.label(RichText::new(owned).size(14.0).color(TEXT_DIM));
            if c.wishlist_count > 0 {
                let mut text = format!("Wishlist: {} items", c.wishlist_count);
                let sums = stats::lines(&c.wishlist);
                if !sums.is_empty() {
                    text = format!("Wishlist: {}  ({} items", sums.join(" + "), c.wishlist_count);
                    if c.wishlist_unpriced > 0 {
                        text.push_str(&format!(", {} without a price", c.wishlist_unpriced));
                    }
                    text.push(')');
                }
                ui.label(RichText::new(text).size(14.0).color(RED));
            }
        });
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
fn form_ui(ui: &mut egui::Ui, f: &mut Form, lookup: &mut Lookup, has_key: bool) -> FormAction {
    ui.set_min_width(FORM_W);
    ui.set_max_width(FORM_W);
    let mut action = FormAction::None;
    let category = f.category;
    let mut formats = formats_for(f.category);
    if !formats.contains(&f.format) {
        formats.push(f.format.clone()); // keep unknown formats editable
    }
    let current_format = f.format.as_str().to_string();

    let busy = f.busy;
    ui.add_enabled_ui(!busy, |ui| {
    search_ui(ui, lookup, category, has_key, &mut action);
    ui.add_space(6.0);
    egui::Grid::new("item_form").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
        ui.label("Title");
        ui.add(egui::TextEdit::singleline(&mut f.title).desired_width(340.0));
        ui.end_row();

        ui.label(match category {
            Category::Music => "Artist",
            Category::Movie => "Director",
            Category::Book => "Author",
        });
        ui.add(egui::TextEdit::singleline(&mut f.creator).desired_width(340.0));
        ui.end_row();

        ui.label("Year");
        ui.add(egui::TextEdit::singleline(&mut f.year).desired_width(80.0));
        ui.end_row();

        ui.label(match category {
            Category::Music => "Label",
            Category::Movie => "Studio",
            Category::Book => "Publisher",
        });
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

        ui.label(if category == Category::Book { "ISBN" } else { "Barcode" });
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

/// "Find online" block at the top of the form: button, key field (TMDB), status line, results.
fn search_ui(ui: &mut egui::Ui, lookup: &mut Lookup, category: Category, has_key: bool, action: &mut FormAction) {
    let movie = category == Category::Movie;
    ui.horizontal(|ui| {
        let label = match category {
            Category::Music => "Find online (MusicBrainz)",
            Category::Movie => "Find online (TMDB)",
            Category::Book => "Find online (Open Library)",
        };
        if ui.add_enabled(!lookup.searching(), egui::Button::new(label)).clicked() {
            *action = FormAction::Search;
        }
        if lookup.searching() {
            ui.spinner();
        }
        let hint = match category {
            Category::Music => "Uses the Barcode, or Title + Artist",
            Category::Movie => "Movies and series, by Title",
            Category::Book => "Uses the ISBN, or Title + Author",
        };
        ui.label(RichText::new(hint).size(13.0).color(TEXT_DIM));
        if movie && has_key {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("API key").clicked() {
                    *action = FormAction::ToggleKey;
                }
            });
        }
    });
    if movie && (lookup.editing_key || !has_key) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("TMDB API key");
            ui.add(egui::TextEdit::singleline(&mut lookup.key_input).password(true).desired_width(260.0));
            if ui.button("Save key").clicked() {
                *action = FormAction::SaveKey;
            }
            ui.hyperlink_to("Get a free key", "https://www.themoviedb.org/settings/api");
        });
    }
    if let Some((text, is_error)) = &lookup.message {
        ui.add_space(2.0);
        ui.label(RichText::new(text).size(14.0).color(if *is_error { RED } else { TEXT_DIM }));
    }
    if lookup.has_results() {
        ui.add_space(4.0);
        let lines = lookup.lines();
        egui::ScrollArea::vertical().id_salt("online_results").max_height(240.0).show(ui, |ui| {
            for (i, (head, details)) in lines.iter().enumerate() {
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
                                ui.add(line(RichText::new(head).strong().color(Color32::WHITE)));
                                ui.add(line(RichText::new(details).size(13.0).color(TEXT_DIM)));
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
    match category {
        Category::Music => {}
        Category::Movie => {
            ui.add_space(4.0);
            ui.label(RichText::new(tmdb::ATTRIBUTION).size(11.0).color(Color32::from_gray(110)));
        }
        Category::Book => {
            ui.add_space(4.0);
            ui.hyperlink_to(RichText::new(openlibrary::CREDIT).size(11.0), openlibrary::SITE);
        }
    }
}
