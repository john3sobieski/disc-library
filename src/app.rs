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
use crate::form::{format_price, formats_for, Form, CURRENCIES};
use crate::i18n::{self, format_label, tf, tp, tr, Lang, Msg};
use crate::models::{Category, Item, ItemData, Status};
use crate::query::{self, SortKey};
use crate::stats::{self, CategoryStats, Stats};
use crate::theme::{self, outline, ACCENT, GOLD, GREEN, RED, ROW_FILL, ROW_STROKE, TEXT_DIM};
use crate::chrome;

// List row geometry (sizes that depend on the density are in `Metrics`).
const MIN_INFO_W: f32 = 220.0;
// Grid geometry: the column count follows the window width, cards stretch to fill it.
const GRID_GAP: f32 = 14.0;
const GRID_PAD: f32 = 8.0;
const GRID_MIN_W_MUSIC: f32 = 210.0;
/// Movies and books have portrait covers.
const GRID_MIN_W_PORTRAIT: f32 = 180.0;
const GRID_MIN_W_MUSIC_COMPACT: f32 = 150.0;
const GRID_MIN_W_PORTRAIT_COMPACT: f32 = 128.0;
/// Width of the add/edit form (also the width of the search results list).
const FORM_W: f32 = 540.0;
/// Width of the "Money spent" window.
const STATS_W: f32 = 460.0;

#[derive(Clone, Copy, PartialEq)]
enum ViewMode {
    List,
    Grid,
}

impl ViewMode {
    fn id(self) -> &'static str {
        match self {
            ViewMode::List => "list",
            ViewMode::Grid => "grid",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "list" => Some(ViewMode::List),
            "grid" => Some(ViewMode::Grid),
            _ => None,
        }
    }
}

/// How much room each item takes. Roomy is the original big-cover look.
#[derive(Clone, Copy, PartialEq)]
enum Density {
    Roomy,
    Compact,
}

impl Density {
    fn id(self) -> &'static str {
        match self {
            Density::Roomy => "roomy",
            Density::Compact => "compact",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "roomy" => Some(Density::Roomy),
            "compact" => Some(Density::Compact),
            _ => None,
        }
    }
}

/// Sizes of a list row for the chosen density.
#[derive(Clone, Copy)]
struct Metrics {
    cover: Vec2,
    title: f32,
    creator: f32,
    meta: f32,
    price: f32,
    pill_font: f32,
    pill_pad: Vec2,
    pill_gap: f32,
    right_w: f32,
    margin: f32,
    gap: f32,
    row_gap: f32,
}

fn metrics(density: Density, category: Category) -> Metrics {
    let portrait = category != Category::Music;
    match density {
        Density::Roomy => Metrics {
            cover: if portrait { Vec2::new(127.0, 190.0) } else { Vec2::splat(190.0) },
            title: 28.0,
            creator: 20.0,
            meta: 16.0,
            price: 30.0,
            pill_font: 17.0,
            pill_pad: Vec2::new(22.0, 7.0),
            pill_gap: 14.0,
            right_w: 240.0,
            margin: 10.0,
            gap: 18.0,
            row_gap: 11.0,
        },
        Density::Compact => Metrics {
            cover: if portrait { Vec2::new(56.0, 84.0) } else { Vec2::splat(84.0) },
            title: 19.0,
            creator: 15.0,
            meta: 13.0,
            price: 21.0,
            pill_font: 13.0,
            pill_pad: Vec2::new(12.0, 4.0),
            pill_gap: 6.0,
            right_w: 170.0,
            margin: 6.0,
            gap: 12.0,
            row_gap: 6.0,
        },
    }
}

#[derive(Clone, Copy, PartialEq)]
enum StatusFilter {
    All,
    Owned,
    Wishlist,
}

impl StatusFilter {
    fn id(self) -> &'static str {
        match self {
            StatusFilter::All => "all",
            StatusFilter::Owned => "owned",
            StatusFilter::Wishlist => "wishlist",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "all" => Some(StatusFilter::All),
            "owned" => Some(StatusFilter::Owned),
            "wishlist" => Some(StatusFilter::Wishlist),
            _ => None,
        }
    }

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

/// A backup export or import running in a background thread.
enum BackupTask {
    Export { rx: mpsc::Receiver<Result<ExportReport, String>>, path: PathBuf },
    Import(mpsc::Receiver<Result<ImportPlan, String>>),
}

/// A save waiting for a cover download that runs in a background thread.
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
            parts.extend(c.first_year.map(|y| tf(Msg::FirstPublished, &[&y])));
            parts.extend(c.isbn.clone().map(|i| tf(Msg::IsbnLine, &[&i])));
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
    density: Density,
    form: Option<Form>,
    pending: Option<Pending>,
    lookup: Lookup,
    /// The user's TMDB key, kept in `settings.json` next to the exe.
    tmdb_key: Option<String>,
    backup: Option<BackupTask>,
    /// Result of the last backup action; the flag marks an error.
    notice: Option<(String, bool)>,
    error: Option<String>,
    /// Accent the visuals were last built for.
    applied_accent: Color32,
    /// The view options as last written to `settings.json`.
    saved_prefs: String,
    focus_search: bool,
    /// Interface language (also stored in `i18n`, which the texts are read from).
    lang: Lang,
}

impl LibraryApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        theme::apply_style(&cc.egui_ctx);

        // Language: the one picked in the app, else the installer's, else English.
        let lang = config::setting("language")
            .and_then(|c| Lang::from_code(&c))
            .or_else(|| config::installer_language().and_then(|c| Lang::from_code(&c)))
            .unwrap_or(Lang::En);
        i18n::set(lang);

        let (db, error) = match Database::open(&config::db_path()) {
            Ok(db) => (Some(db), None),
            Err(e) => (None, Some(tf(Msg::CannotOpenDb, &[&e]))),
        };
        let saved = |key: &str| config::setting(key);
        let tab = saved("ui_tab").and_then(|s| Category::parse(&s)).unwrap_or(Category::Music);
        cc.egui_ctx.set_visuals(theme::visuals(theme::accent(tab)));
        let mut app = Self {
            db,
            all: Vec::new(),
            rows: Vec::new(),
            search: String::new(),
            sort: saved("ui_sort").and_then(|s| SortKey::from_id(&s)).unwrap_or_default(),
            stats: Stats::default(),
            stats_open: false,
            tab,
            filter: saved("ui_filter").and_then(|s| StatusFilter::parse(&s)).unwrap_or(StatusFilter::All),
            view: saved("ui_view").and_then(|s| ViewMode::parse(&s)).unwrap_or(ViewMode::List),
            density: saved("ui_density").and_then(|s| Density::parse(&s)).unwrap_or(Density::Roomy),
            form: None,
            pending: None,
            lookup: Lookup::default(),
            tmdb_key: config::tmdb_key(),
            backup: None,
            notice: None,
            error,
            applied_accent: theme::accent(tab),
            saved_prefs: String::new(),
            focus_search: false,
            lang,
        };
        app.saved_prefs = app.prefs().iter().map(|(k, v)| format!("{k}={v};")).collect();
        app.reload();
        app
    }

    /// The view options that survive a restart.
    fn prefs(&self) -> [(&'static str, String); 5] {
        [
            ("ui_tab", self.tab.as_str().to_string()),
            ("ui_filter", self.filter.id().to_string()),
            ("ui_view", self.view.id().to_string()),
            ("ui_density", self.density.id().to_string()),
            ("ui_sort", self.sort.id().to_string()),
        ]
    }

    /// Writes the view options to `settings.json` when they changed.
    fn save_prefs(&mut self) {
        let prefs = self.prefs();
        let joined: String = prefs.iter().map(|(k, v)| format!("{k}={v};")).collect();
        if joined == self.saved_prefs {
            return;
        }
        self.saved_prefs = joined;
        let pairs: Vec<(&str, &str)> = prefs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let _ = config::save_settings(&pairs);
    }

    /// Switches the interface language and remembers it. Texts already on screen (messages)
    /// keep the old language until they are replaced.
    fn set_language(&mut self, lang: Lang) {
        if lang == self.lang {
            return;
        }
        self.lang = lang;
        i18n::set(lang);
        let _ = config::save_settings(&[("language", lang.code())]);
    }

    /// Ctrl+F (search), Ctrl+N (add), Esc (close the open window).
    fn handle_keys(&mut self, ctx: &egui::Context) {
        let popup_open = ctx.memory(|m| m.any_popup_open());
        let (find, add, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::F),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
                // An open drop-down list gets Esc first.
                !popup_open && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        let modal = self.form.is_some() || self.stats_open;
        if find && !modal {
            self.focus_search = true;
        }
        if add && !modal {
            self.open_form(Form::new(self.tab));
        }
        if esc {
            self.close_modal();
        }
    }

    /// Closes the open window (Esc or a click outside it). The form stays open while a cover downloads.
    fn close_modal(&mut self) {
        if self.form.as_ref().is_some_and(|f| !f.busy) {
            self.form = None;
        } else if self.form.is_none() && self.stats_open {
            self.stats_open = false;
        }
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
            Err(e) => self.error = Some(tf(Msg::CannotLoadItems, &[&e])),
        }
        // Totals cover the whole collection, whatever tab, filter or search is active.
        match db.list(None, None) {
            Ok(items) => self.stats = stats::compute(&items),
            Err(e) => self.error = Some(tf(Msg::CannotLoadTotals, &[&e])),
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
            tp(Msg::ItemsCount, self.rows.len(), &[&self.rows.len()])
        } else {
            tp(Msg::ItemsCountOf, self.all.len(), &[&self.rows.len(), &self.all.len()])
        }
    }

    /// Asks where to save, then writes the backup in a background thread.
    fn start_export(&mut self) {
        let Some(db) = &self.db else { return };
        let (items, now) = match (db.list(None, None), db.now_utc()) {
            (Ok(items), Ok(now)) => (items, now),
            (Err(e), _) | (_, Err(e)) => {
                self.notice = Some((tf(Msg::CannotReadLibrary, &[&e]), true));
                return;
            }
        };
        let name = format!("stacklog-backup-{}.zip", &now[..10]);
        let Some(mut path) =
            rfd::FileDialog::new().set_file_name(name).add_filter(tr(Msg::FilterBackupZip), &["zip"]).save_file()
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
        self.notice = Some((tr(Msg::SavingBackup).into(), false));
        self.backup = Some(BackupTask::Export { rx, path });
    }

    /// Asks which backup to read, then prepares the import in a background thread.
    fn start_import(&mut self) {
        let Some(db) = &self.db else { return };
        let existing = match db.list(None, None) {
            Ok(items) => items,
            Err(e) => {
                self.notice = Some((tf(Msg::CannotReadLibrary, &[&e]), true));
                return;
            }
        };
        let Some(path) = rfd::FileDialog::new().add_filter(tr(Msg::FilterBackupZip), &["zip"]).pick_file() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(backup::plan_import(&path, &existing, &config::covers_dir()));
        });
        self.notice = Some((tr(Msg::ReadingBackup).into(), false));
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
            Err(TryRecvError::Disconnected) => Err(tr(Msg::BackupStopped).to_string()),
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
                        (tf(Msg::ImportFailed, &[&e]), true)
                    }
                }
            }
            (Ok(Done::Export(_)), _) => (tr(Msg::BackupFinished).into(), false),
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
                    return self.lookup.message = Some((tr(Msg::EnterTmdbKey).into(), true));
                };
                let title = form.title.clone();
                if title.trim().is_empty() {
                    return self.lookup.message = Some((tr(Msg::FillTitleFirst).into(), true));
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
            self.lookup.message = Some((tr(Msg::BadTmdbKeyFormat).into(), true));
            return;
        }
        match config::save_tmdb_key(&key) {
            Ok(()) => {
                self.tmdb_key = Some(key);
                self.lookup.key_input.clear();
                self.lookup.editing_key = false;
                self.lookup.message = Some((tr(Msg::KeySaved).into(), false));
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
                self.lookup.message = Some((tr(Msg::SearchStopped).into(), true));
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
                    self.lookup.message = Some((tr(Msg::NothingFound).into(), false));
                }
            }
        }
    }

    fn tabs_ui(&mut self, ui: &mut egui::Ui) {
        let mut new_tab = self.tab;
        ui.columns(3, |cols| {
            let tabs = [
                (Category::Music, tr(Msg::TabMusic)),
                (Category::Movie, tr(Msg::TabMovies)),
                (Category::Book, tr(Msg::TabBooks)),
            ];
            for (i, (cat, label)) in tabs.into_iter().enumerate() {
                let ui = &mut cols[i];
                let accent = theme::accent(cat);
                let selected = self.tab == cat;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
                let hovered = resp.hovered();
                let fill = if selected {
                    accent.gamma_multiply(0.14)
                } else if hovered {
                    Color32::from_gray(14)
                } else {
                    Color32::BLACK
                };
                let stroke = if selected { accent.gamma_multiply(0.8) } else { ROW_STROKE };
                let text_color = if selected { Color32::WHITE } else if hovered { Color32::from_gray(200) } else { TEXT_DIM };
                let painter = ui.painter();
                painter.rect(rect, 10, fill, outline(stroke), egui::StrokeKind::Inside);
                painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, FontId::proportional(18.0), text_color);
                if selected {
                    let y = rect.bottom() - 3.0;
                    painter.line_segment(
                        [Pos2::new(rect.left() + 18.0, y), Pos2::new(rect.right() - 18.0, y)],
                        Stroke::new(2.5_f32, accent),
                    );
                }
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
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
        let accent = theme::accent(self.tab);
        let prev = self.filter;
        let (mut do_export, mut do_import) = (false, false);
        // First row: what to show on the left, actions on the right.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (f, label) in [
                (StatusFilter::All, tr(Msg::All)),
                (StatusFilter::Owned, tr(Msg::Owned)),
                (StatusFilter::Wishlist, tr(Msg::Wishlist)),
            ] {
                if theme::seg(ui, self.filter == f, label, accent).clicked() {
                    self.filter = f;
                }
            }
            ui.add_space(10.0);
            ui.label(RichText::new(self.count_text()).color(TEXT_DIM));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                // The language picker sits at the far right.
                let mut picked = self.lang;
                egui::ComboBox::from_id_salt("language")
                    .width(96.0)
                    .selected_text(self.lang.native_name())
                    .show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            ui.selectable_value(&mut picked, l, l.native_name());
                        }
                    })
                    .response
                    .on_hover_text(tr(Msg::LanguageHover));
                if picked != self.lang {
                    self.set_language(picked);
                }
                if theme::primary_button(ui, tr(Msg::AddButton), accent).on_hover_text(tr(Msg::AddHover)).clicked() {
                    self.open_form(Form::new(self.tab));
                }
                if ui.button(tr(Msg::SpentButton)).on_hover_text(tr(Msg::SpentHover)).clicked() {
                    self.stats_open = !self.stats_open;
                }
                ui.add_enabled_ui(self.backup.is_none() && self.db.is_some(), |ui| {
                    ui.menu_button(tr(Msg::BackupMenu), |ui| {
                        if ui.button(tr(Msg::ExportBackup)).clicked() {
                            ui.close_menu();
                            do_export = true;
                        }
                        if ui.button(tr(Msg::ImportBackup)).clicked() {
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
        ui.add_space(8.0);
        // Second row: search and sorting on the left, how the list looks on the right.
        let (prev_search, prev_sort) = (self.search.clone(), self.sort);
        ui.horizontal(|ui| {
            let search_id = egui::Id::new("search_box");
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .id(search_id)
                    .hint_text(tr(Msg::SearchHint))
                    .margin(egui::Margin::symmetric(8, 7))
                    .desired_width(320.0),
            )
            .on_hover_text(tr(Msg::SearchHover));
            if self.focus_search {
                ui.memory_mut(|m| m.request_focus(search_id));
                self.focus_search = false;
            }
            if !self.search.is_empty() && ui.small_button(tr(Msg::ClearSmall)).clicked() {
                self.search.clear();
            }
            ui.add_space(6.0);
            ui.label(RichText::new(tr(Msg::SortLabel)).color(TEXT_DIM));
            egui::ComboBox::from_id_salt("sort").selected_text(self.sort.label()).show_ui(ui, |ui| {
                for key in SortKey::ALL {
                    ui.selectable_value(&mut self.sort, key, key.label());
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (d, label) in [(Density::Compact, tr(Msg::DensityCompact)), (Density::Roomy, tr(Msg::DensityRoomy))] {
                    if theme::seg(ui, self.density == d, label, accent).clicked() {
                        self.density = d;
                    }
                }
                ui.add_space(10.0);
                for (v, label) in [(ViewMode::Grid, tr(Msg::ViewGrid)), (ViewMode::List, tr(Msg::ViewList))] {
                    if theme::seg(ui, self.view == v, label, accent).clicked() {
                        self.view = v;
                    }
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

    /// Error and backup messages as small framed lines above the list.
    fn messages_ui(&mut self, ui: &mut egui::Ui) {
        fn chip(ui: &mut egui::Ui, text: &str, color: Color32, dismiss: bool) -> bool {
            let mut clicked = false;
            egui::Frame::new()
                .fill(color.gamma_multiply(0.10))
                .stroke(outline(color.gamma_multiply(0.45)))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(text).color(color));
                        if dismiss && ui.small_button(tr(Msg::Dismiss)).clicked() {
                            clicked = true;
                        }
                    });
                });
            ui.add_space(6.0);
            clicked
        }
        if let Some(err) = &self.error {
            chip(ui, err, RED, false);
        }
        let accent = theme::accent(self.tab);
        let mut dismiss = false;
        if let Some((text, is_error)) = &self.notice {
            let color = if *is_error { RED } else { accent };
            dismiss = chip(ui, text, color, self.backup.is_none());
        }
        if dismiss {
            self.notice = None;
        }
    }

    fn list_ui(&mut self, ui: &mut egui::Ui) {
        let tab = self.tab;
        let accent = theme::accent(tab);
        let m = metrics(self.density, tab);
        let compact = self.density == Density::Compact;
        let view = self.view;
        let mut open: Option<i64> = None;
        let (mut want_add, mut clear_search) = (false, false);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if self.rows.is_empty() {
                let (empty_text, glyph) = match tab {
                    Category::Music => (Msg::NoCdsYet, "CD"),
                    Category::Movie => (Msg::NoMoviesYet, "DVD"),
                    Category::Book => (Msg::NoBooksYet, tr(Msg::GlyphBook)),
                };
                let no_matches = !self.all.is_empty();
                let (headline, hint) = if no_matches {
                    (tf(Msg::NoMatches, &[&self.search.trim()]), tr(Msg::NoMatchesHint).to_string())
                } else if self.filter != StatusFilter::All {
                    let nothing = if self.filter == StatusFilter::Owned { Msg::NothingOwned } else { Msg::NothingWishlist };
                    (tr(nothing).to_string(), tr(Msg::NothingHint).to_string())
                } else {
                    (tr(empty_text).to_string(), tr(Msg::EmptyHint).to_string())
                };
                ui.add_space(60.0);
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(88.0), Sense::hover());
                    let painter = ui.painter();
                    painter.circle_filled(rect.center(), 42.0, accent.gamma_multiply(0.10));
                    painter.circle_stroke(rect.center(), 42.0, Stroke::new(2.0_f32, accent.gamma_multiply(0.6)));
                    painter.text(rect.center(), egui::Align2::CENTER_CENTER, glyph, FontId::proportional(22.0), accent);
                    ui.add_space(6.0);
                    ui.label(RichText::new(headline).size(22.0).strong().color(Color32::WHITE));
                    ui.label(RichText::new(hint).size(16.0).color(TEXT_DIM));
                    ui.add_space(8.0);
                    if no_matches {
                        if ui.button(tr(Msg::ClearSearch)).clicked() {
                            clear_search = true;
                        }
                    } else if self.filter == StatusFilter::All && theme::primary_button(ui, tr(Msg::AddItemButton), accent).clicked() {
                        want_add = true;
                    }
                });
            }
            match view {
                ViewMode::List => {
                    for row in &self.rows {
                        if row_ui(ui, row, &m, accent) {
                            open = Some(row.item.id);
                        }
                    }
                }
                ViewMode::Grid => {
                    // Spare room for the scroll bar so the last column is never clipped.
                    let avail = (ui.available_width() - 16.0).max(GRID_MIN_W_MUSIC_COMPACT);
                    let min_w = match (tab == Category::Music, compact) {
                        (true, false) => GRID_MIN_W_MUSIC,
                        (true, true) => GRID_MIN_W_MUSIC_COMPACT,
                        (false, false) => GRID_MIN_W_PORTRAIT,
                        (false, true) => GRID_MIN_W_PORTRAIT_COMPACT,
                    };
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
                                if card_ui(ui, row, cover, compact, accent) {
                                    open = Some(row.item.id);
                                }
                            }
                        });
                    }
                }
            }
        });
        if want_add {
            self.open_form(Form::new(self.tab));
        }
        if clear_search {
            self.search.clear();
            self.apply_view();
        }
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
        let title = if form.id.is_some() { tr(Msg::FormEdit) } else { tr(Msg::FormAdd) };
        let accent = theme::accent(form.category);
        egui::Window::new(title)
            .title_bar(false)
            .frame(theme::window_frame())
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(FORM_W);
                let closed = theme::window_header(ui, title, accent);
                action = form_ui(ui, &mut form, &mut self.lookup, self.tmdb_key.is_some(), accent);
                if closed && !form.busy && matches!(action, FormAction::None) {
                    action = FormAction::Cancel;
                }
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
                        Category::Book => tr(Msg::PickedBook),
                        _ => tr(Msg::PickedDefault),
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
                        Err(e) => self.error = Some(tf(Msg::CannotDelete, &[&e])),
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
        let mut close = false;
        egui::Window::new("money_spent")
            .title_bar(false)
            .frame(theme::window_frame())
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(STATS_W);
                ui.spacing_mut().item_spacing.y = 8.0;
                close = theme::window_header(ui, tr(Msg::StatsTitle), ACCENT);
                let s = &self.stats;
                stats_block(ui, tr(Msg::StatsMusic), s.category(Category::Music), theme::accent(Category::Music));
                stats_block(ui, tr(Msg::StatsMovies), s.category(Category::Movie), theme::accent(Category::Movie));
                stats_block(ui, tr(Msg::StatsBooks), s.category(Category::Book), theme::accent(Category::Book));
                ui.separator();
                stats_block(ui, tr(Msg::StatsAll), &s.overall(), ACCENT);
                ui.label(
                    RichText::new(tr(Msg::StatsNote))
                        .size(12.0)
                        .color(TEXT_DIM),
                );
            });
        self.stats_open = !close;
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
                    f.error = Some(tr(Msg::DownloadStopped).into());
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
                        let blank_placeholder = e == covers::not_supported() && url.starts_with(openlibrary::COVERS_HOST);
                        if (e == covers::not_found() || blank_placeholder) && from_catalog {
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
        self.handle_keys(ctx);
        let accent = theme::accent(self.tab);
        if accent != self.applied_accent {
            ctx.set_visuals(theme::visuals(accent));
            self.applied_accent = accent;
        }
        chrome::title_bar(ctx);
        let panel = egui::Frame::new().fill(Color32::BLACK).inner_margin(16);
        egui::CentralPanel::default().frame(panel).show(ctx, |ui| {
            self.tabs_ui(ui);
            ui.add_space(10.0);
            self.toolbar_ui(ui);
            ui.add_space(10.0);
            self.messages_ui(ui);
            self.list_ui(ui);
        });
        if self.form.is_some() || self.stats_open {
            // A click outside an open drop-down only closes the drop-down, as with Esc.
            let popup_open = ctx.memory(|m| m.any_popup_open());
            if theme::modal_backdrop(ctx, chrome::TITLE_H) && !popup_open {
                self.close_modal();
            }
        }
        self.form_window(ctx);
        self.stats_window(ctx);
        self.save_prefs();
        chrome::edges(ctx);
    }
}

/// What a finished background backup task hands back.
enum Done {
    Export(ExportReport),
    Import(ImportPlan),
}

/// Drop-down list of currencies. A code that is not in the list (old data) stays selectable.
fn currency_picker(ui: &mut egui::Ui, currency: &mut String) {
    let text = if currency.is_empty() { tr(Msg::CurrencyPlaceholder) } else { currency.as_str() };
    egui::ComboBox::from_id_salt("currency").width(70.0).height(360.0).selected_text(text).show_ui(ui, |ui| {
        let current = currency.clone();
        if !current.is_empty() && !CURRENCIES.contains(&current.as_str()) {
            ui.selectable_value(currency, current.clone(), current);
        }
        for code in CURRENCIES {
            ui.selectable_value(currency, code.to_string(), code);
        }
    });
}

fn export_summary(r: &ExportReport, path: &Path) -> String {
    let mut text = tf(
        Msg::BackupSaved,
        &[&path.display(), &tp(Msg::ItemsCount, r.items, &[&r.items]), &tp(Msg::CoversCount, r.covers, &[&r.covers])],
    );
    if r.covers_missing > 0 {
        text.push(' ');
        text.push_str(&tp(Msg::CoversNotIncluded, r.covers_missing, &[&r.covers_missing]));
    }
    text
}

fn import_summary(p: &ImportPlan) -> String {
    let mut parts = Vec::new();
    if p.new_items.is_empty() {
        parts.push(tr(Msg::NothingToImport).to_string());
    } else {
        parts.push(tp(Msg::ImportedItems, p.new_items.len(), &[&p.new_items.len()]));
    }
    if p.duplicates > 0 {
        parts.push(tp(Msg::DuplicatesSkipped, p.duplicates, &[&p.duplicates]));
    }
    if p.invalid > 0 {
        parts.push(tp(Msg::InvalidEntries, p.invalid, &[&p.invalid]));
    }
    if p.covers_missing > 0 {
        parts.push(tp(Msg::CoversNotRestored, p.covers_missing, &[&p.covers_missing]));
    }
    parts.join(" ")
}


fn status_style(status: Status) -> (&'static str, Color32) {
    match status {
        Status::Owned => (tr(Msg::Owned), GREEN),
        Status::Wishlist => (tr(Msg::Wishlist), RED),
    }
}

/// One block of the "Money spent" window: spent amounts (gold), item counts, wishlist total.
fn stats_block(ui: &mut egui::Ui, title: &str, c: &CategoryStats, accent: Color32) {
    egui::Frame::new()
        .fill(ROW_FILL)
        .stroke(outline(accent.gamma_multiply(0.35)))
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(STATS_W - 26.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::new(10.0, 22.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, accent);
                ui.label(RichText::new(title).size(18.0).strong().color(Color32::WHITE));
            });
            let spent = stats::lines(&c.spent);
            if spent.is_empty() {
                ui.label(RichText::new("\u{2014}").size(24.0).color(TEXT_DIM));
            }
            for line in spent {
                ui.label(RichText::new(line).size(24.0).strong().color(GOLD));
            }
            let mut owned = tf(Msg::StatOwned, &[&c.owned_count]);
            if c.owned_unpriced > 0 {
                owned.push_str(", ");
                owned.push_str(&tf(Msg::StatUnpricedNotCounted, &[&c.owned_unpriced]));
            }
            ui.label(RichText::new(owned).size(14.0).color(TEXT_DIM));
            if c.wishlist_count > 0 {
                let count = tp(Msg::ItemsCount, c.wishlist_count, &[&c.wishlist_count]);
                let sums = stats::lines(&c.wishlist);
                let body = if sums.is_empty() {
                    count
                } else {
                    let mut inner = count;
                    if c.wishlist_unpriced > 0 {
                        inner.push_str(", ");
                        inner.push_str(&tf(Msg::StatWithoutPrice, &[&c.wishlist_unpriced]));
                    }
                    format!("{}  ({inner})", sums.join(" + "))
                };
                let text = tf(Msg::StatWishlist, &[&body]);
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
fn right_panel_ui(ui: &mut egui::Ui, d: &ItemData, m: &Metrics) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(m.right_w, m.cover.y), Sense::hover());
    let (price, price_color) = price_galley(ui, d, m.price);
    let pill = Pill::new(ui, d.status, m.pill_font, m.pill_pad);
    let top = rect.center().y - (price.size().y + m.pill_gap + pill.size.y) / 2.0;
    let painter = ui.painter();
    // Thin divider between the info block and the panel.
    let inset = (m.cover.y * 0.075).max(6.0);
    painter.vline(rect.left() - m.gap / 2.0, (rect.top() + inset)..=(rect.bottom() - inset), outline(ROW_STROKE));
    painter.galley(Pos2::new(rect.center().x - price.size().x / 2.0, top), price.clone(), price_color);
    pill.paint(ui, Pos2::new(rect.center().x - pill.size.x / 2.0, top + price.size().y + m.pill_gap));
}

/// Draws one list row. Returns true if the row was clicked.
fn row_ui(ui: &mut egui::Ui, row: &Row, m: &Metrics, accent: Color32) -> bool {
    let d = &row.item.data;
    // Approximate inner width: frame margin and stroke on both sides.
    let inner_w = ui.available_width() - 2.0 * (m.margin + 1.0);
    // Columns: cover | info (takes what is left) | right panel (price + status).
    let info_w = (inner_w - m.cover.x - m.right_w - 2.0 * m.gap).max(MIN_INFO_W);

    let frame = egui::Frame::new()
        .fill(ROW_FILL)
        .stroke(outline(ROW_STROKE))
        .corner_radius(10)
        .inner_margin(m.margin as i8);
    let out = frame.show(ui, |ui| {
        ui.set_width(inner_w);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = m.gap;
            cover_ui(ui, row, m.cover, accent);

            // Title block, centered vertically next to the cover.
            ui.allocate_ui_with_layout(Vec2::new(info_w, m.cover.y), Layout::top_down(Align::LEFT), |ui| {
                ui.set_min_size(Vec2::new(info_w, m.cover.y));
                ui.spacing_mut().item_spacing.y = 3.0;
                let text_h = (m.title + m.creator + m.meta) * 1.25 + 8.0;
                ui.add_space(((m.cover.y - text_h) / 2.0).max(0.0));
                let line = |text: RichText| egui::Label::new(text).wrap_mode(egui::TextWrapMode::Truncate);
                ui.add(line(RichText::new(&d.title).size(m.title).strong().color(Color32::WHITE)));
                if let Some(creator) = &d.creator {
                    ui.add(line(RichText::new(creator).size(m.creator).color(Color32::from_gray(190))));
                }
                let mut meta: Vec<String> = Vec::new();
                if let Some(y) = d.year {
                    meta.push(y.to_string());
                }
                if let Some(l) = &d.label_or_studio {
                    meta.push(l.clone());
                }
                meta.push(format_label(&d.format));
                ui.add(line(RichText::new(meta.join("  \u{B7}  ")).size(m.meta).color(TEXT_DIM)));
            });

            right_panel_ui(ui, d, m);
        });
    });

    let id = ui.id().with(("row", row.item.id));
    let resp = ui
        .interact(out.response.rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_stroke(out.response.rect, 10, outline(accent.gamma_multiply(0.7)), egui::StrokeKind::Inside);
    }
    ui.add_space(m.row_gap);
    resp.clicked()
}

/// Draws one grid card. `cover` is the cover size, the card is that plus the padding.
/// Returns true if the card was clicked.
fn card_ui(ui: &mut egui::Ui, row: &Row, cover: Vec2, compact: bool, accent: Color32) -> bool {
    let d = &row.item.data;
    let (title_size, creator_size, pill_font, pill_pad, price_size) =
        if compact { (14.0, 12.0, 11.0, Vec2::new(8.0, 2.0), 13.0) } else { (16.0, 14.0, 13.0, Vec2::new(10.0, 3.0), 15.0) };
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
            cover_ui(ui, row, cover, accent);
            ui.add_space(4.0);

            // Status gets its own line under the cover, so long labels never run into the price.
            let pill = Pill::new(ui, d.status, pill_font, pill_pad);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(cover.x, pill.size.y), Sense::hover());
            pill.paint(ui, rect.left_top());

            let line = |text: RichText| egui::Label::new(text).wrap_mode(egui::TextWrapMode::Truncate);
            ui.add(line(RichText::new(&d.title).size(title_size).strong().color(Color32::WHITE)));
            // A non-breaking space keeps the height equal when there is no artist.
            let creator = d.creator.as_deref().unwrap_or("\u{A0}");
            ui.add(line(RichText::new(creator).size(creator_size).color(Color32::from_gray(170))));
            ui.add_space(2.0);

            // Price on the last line. Without a price the line stays empty, so cards in a row keep one height.
            let (price, color) = price_galley(ui, d, price_size);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(cover.x, price.size().y), Sense::hover());
            if d.price_minor.is_some() {
                ui.painter().with_clip_rect(rect).galley(rect.left_top(), price, color);
            }
        });
    });
    let id = ui.id().with(("card", row.item.id));
    let resp = ui.interact(out.response.rect, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_stroke(out.response.rect, 10, outline(accent.gamma_multiply(0.7)), egui::StrokeKind::Inside);
    }
    resp.clicked()
}

/// Cover image, or a dark placeholder with the first letter of the title.
fn cover_ui(ui: &mut egui::Ui, row: &Row, size: Vec2, accent: Color32) {
    match &row.cover_uri {
        Some(uri) => {
            ui.allocate_ui(size, |ui| {
                ui.set_min_size(size);
                ui.add(egui::Image::new(uri.as_str()).fit_to_exact_size(size).corner_radius(6));
            });
        }
        None => {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().rect_filled(rect, 6, accent.gamma_multiply(0.12));
            let initial = row.item.data.title.chars().next().map(|c| c.to_uppercase().to_string());
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                initial.unwrap_or_default(),
                FontId::proportional((size.min_elem() * 0.3).clamp(20.0, 64.0)),
                accent.gamma_multiply(0.7),
            );
        }
    }
}

/// Form contents. Returns what the user asked for this frame.
fn form_ui(ui: &mut egui::Ui, f: &mut Form, lookup: &mut Lookup, has_key: bool, accent: Color32) -> FormAction {
    ui.set_min_width(FORM_W);
    ui.set_max_width(FORM_W);
    let mut action = FormAction::None;
    let category = f.category;
    let mut formats = formats_for(f.category);
    if !formats.contains(&f.format) {
        formats.push(f.format.clone()); // keep unknown formats editable
    }
    let current_format = format_label(&f.format);

    let busy = f.busy;
    ui.add_enabled_ui(!busy, |ui| {
    search_ui(ui, lookup, category, has_key, &mut action);
    ui.add_space(6.0);
    egui::Grid::new("item_form").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
        ui.label(tr(Msg::LabelTitle));
        ui.add(egui::TextEdit::singleline(&mut f.title).desired_width(410.0));
        ui.end_row();

        ui.label(match category {
            Category::Music => tr(Msg::LabelArtist),
            Category::Movie => tr(Msg::LabelDirector),
            Category::Book => tr(Msg::LabelAuthor),
        });
        ui.add(egui::TextEdit::singleline(&mut f.creator).desired_width(410.0));
        ui.end_row();

        ui.label(tr(Msg::LabelYear));
        ui.add(egui::TextEdit::singleline(&mut f.year).desired_width(80.0));
        ui.end_row();

        ui.label(match category {
            Category::Music => tr(Msg::LabelRecordLabel),
            Category::Movie => tr(Msg::LabelStudio),
            Category::Book => tr(Msg::LabelPublisher),
        });
        ui.add(egui::TextEdit::singleline(&mut f.label_or_studio).desired_width(410.0));
        ui.end_row();

        ui.label(tr(Msg::LabelFormat));
        egui::ComboBox::from_id_salt("format").selected_text(current_format).show_ui(ui, |ui| {
            for opt in &formats {
                ui.selectable_value(&mut f.format, opt.clone(), format_label(opt));
            }
        });
        ui.end_row();

        ui.label(tr(Msg::LabelStatus));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (status, label) in [(Status::Owned, tr(Msg::Owned)), (Status::Wishlist, tr(Msg::Wishlist))] {
                if theme::seg(ui, f.status == status, label, accent).clicked() {
                    f.status = status;
                }
            }
        });
        ui.end_row();

        ui.label(tr(Msg::LabelPrice));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut f.price).hint_text("12.99").desired_width(90.0));
            currency_picker(ui, &mut f.currency);
        });
        ui.end_row();

        ui.label(tr(Msg::LabelStoreLink));
        ui.add(egui::TextEdit::singleline(&mut f.url).desired_width(410.0));
        ui.end_row();

        ui.label(tr(Msg::LabelCover));
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut f.cover_path)
                    .hint_text(tr(Msg::CoverHint))
                    .desired_width(250.0),
            );
            if ui.button(tr(Msg::Browse)).clicked() {
                let picked = rfd::FileDialog::new().add_filter(tr(Msg::FilterImages), &["png", "jpg", "jpeg"]).pick_file();
                if let Some(p) = picked {
                    f.cover_path = p.display().to_string();
                }
            }
        });
        ui.end_row();

        ui.label(if category == Category::Book { tr(Msg::LabelIsbn) } else { tr(Msg::LabelBarcode) });
        ui.add(egui::TextEdit::singleline(&mut f.barcode).desired_width(200.0));
        ui.end_row();

        ui.label(tr(Msg::LabelNotes));
        ui.add(egui::TextEdit::multiline(&mut f.notes).desired_rows(3).desired_width(410.0));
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
            ui.label(tr(Msg::DownloadingCover));
        });
        return FormAction::None;
    }

    ui.separator();
    ui.horizontal(|ui| {
        if theme::primary_button(ui, tr(Msg::Save), accent).clicked() {
            action = FormAction::Save;
        }
        if ui.button(tr(Msg::Cancel)).clicked() {
            action = FormAction::Cancel;
        }
        if f.id.is_some() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if f.confirm_delete {
                    if ui.button(RichText::new(tr(Msg::YesDelete)).color(RED)).clicked() {
                        action = FormAction::Delete;
                    }
                    if ui.button(tr(Msg::No)).clicked() {
                        f.confirm_delete = false;
                    }
                } else if ui.button(RichText::new(tr(Msg::Delete)).color(RED)).clicked() {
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
            Category::Music => tr(Msg::FindMusic),
            Category::Movie => tr(Msg::FindMovie),
            Category::Book => tr(Msg::FindBook),
        };
        if ui.add_enabled(!lookup.searching(), egui::Button::new(label)).clicked() {
            *action = FormAction::Search;
        }
        if lookup.searching() {
            ui.spinner();
        }
        let hint = match category {
            Category::Music => tr(Msg::HintMusic),
            Category::Movie => tr(Msg::HintMovie),
            Category::Book => tr(Msg::HintBook),
        };
        ui.label(RichText::new(hint).size(13.0).color(TEXT_DIM));
        if movie && has_key {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button(tr(Msg::ApiKeyButton)).clicked() {
                    *action = FormAction::ToggleKey;
                }
            });
        }
    });
    if movie && (lookup.editing_key || !has_key) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(tr(Msg::TmdbKeyLabel));
            ui.add(egui::TextEdit::singleline(&mut lookup.key_input).password(true).desired_width(260.0));
            if ui.button(tr(Msg::SaveKey)).clicked() {
                *action = FormAction::SaveKey;
            }
            ui.hyperlink_to(tr(Msg::GetFreeKey), "https://www.themoviedb.org/settings/api");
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
                                if ui.button(tr(Msg::UseButton)).clicked() {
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
            ui.hyperlink_to(RichText::new(tr(Msg::BookCredit)).size(11.0), openlibrary::SITE);
        }
    }
}
