//! Add/edit form state and its text <-> data conversion. No UI code here.

use crate::api::musicbrainz::Candidate;
use crate::i18n::{tr, Msg};
use crate::api::{openlibrary, tmdb};
use crate::models::{Category, Format, Item, ItemData, Status};

/// Fallback currency for new items when the installer did not set one.
pub const DEFAULT_CURRENCY: &str = "EUR";

/// Currencies offered in the form's drop-down list. Add more codes here if needed.
pub const CURRENCIES: [&str; 16] = [
    "EUR", "USD", "GBP", "CHF", "PLN", "CZK", "SEK", "NOK", "DKK", "HUF", "JPY", "CAD", "AUD", "UAH", "TRY", "RUB",
];

/// Currency pre-filled in new items: the installer's choice if it is in `CURRENCIES`, else the fallback.
pub fn default_currency() -> String {
    crate::config::installer_currency()
        .filter(|c| CURRENCIES.contains(&c.as_str()))
        .unwrap_or_else(|| DEFAULT_CURRENCY.to_string())
}

/// Formats offered in the form for a category.
pub fn formats_for(category: Category) -> Vec<Format> {
    match category {
        Category::Music => vec![Format::Cd],
        Category::Movie => vec![Format::Dvd, Format::BluRay, Format::Uhd4k],
        Category::Book => vec![Format::Hardcover, Format::Paperback],
    }
}

/// Parses "12.99" or "12,99" into minor units. Empty input means no price.
pub fn parse_price(input: &str) -> Result<Option<i64>, String> {
    let s = input.trim().replace(',', ".");
    if s.is_empty() {
        return Ok(None);
    }
    let bad = || tr(Msg::PriceInvalid).to_string();
    let (whole, frac) = s.split_once('.').unwrap_or((s.as_str(), ""));
    let digits = |p: &str| p.chars().all(|c| c.is_ascii_digit());
    if !digits(whole) || !digits(frac) || frac.len() > 2 || (whole.is_empty() && frac.is_empty()) {
        return Err(bad());
    }
    let w: i64 = if whole.is_empty() { 0 } else { whole.parse().map_err(|_| bad())? };
    let f: i64 = match frac.len() {
        0 => 0,
        1 => frac.parse::<i64>().map_err(|_| bad())? * 10,
        _ => frac.parse::<i64>().map_err(|_| bad())?,
    };
    w.checked_mul(100).and_then(|v| v.checked_add(f)).map(Some).ok_or_else(bad)
}

/// "1999" + "EUR" -> "19.99 EUR".
pub fn format_price(minor: i64, currency: Option<&str>) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    let mut out = format!("{sign}{}.{:02}", abs / 100, abs % 100);
    if let Some(c) = currency.filter(|c| !c.is_empty()) {
        out.push(' ');
        out.push_str(c);
    }
    out
}

fn opt(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

/// Editable copy of an item, all fields as text for the UI.
#[derive(Debug, Clone)]
pub struct Form {
    /// `None` for a new item.
    pub id: Option<i64>,
    pub category: Category,
    pub format: Format,
    pub status: Status,
    pub title: String,
    pub creator: String,
    pub year: String,
    pub label_or_studio: String,
    pub barcode: String,
    pub price: String,
    pub currency: String,
    pub url: String,
    pub cover_path: String,
    pub notes: String,
    /// `external_id` is not editable by hand, but must survive an edit.
    pub external_id: Option<String>,
    pub error: Option<String>,
    pub confirm_delete: bool,
    /// True while a cover download is running; the form is locked.
    pub busy: bool,
    /// Cover path the item had when the form was opened (for cleanup).
    pub original_cover: Option<String>,
}

impl Form {
    pub fn new(category: Category) -> Self {
        Self {
            id: None,
            category,
            format: formats_for(category).remove(0),
            status: Status::Owned,
            title: String::new(),
            creator: String::new(),
            year: String::new(),
            label_or_studio: String::new(),
            barcode: String::new(),
            price: String::new(),
            currency: default_currency(),
            url: String::new(),
            cover_path: String::new(),
            notes: String::new(),
            external_id: None,
            error: None,
            confirm_delete: false,
            busy: false,
            original_cover: None,
        }
    }

    pub fn from_item(item: &Item) -> Self {
        let d = &item.data;
        let text = |o: &Option<String>| o.clone().unwrap_or_default();
        Self {
            id: Some(item.id),
            category: d.category,
            format: d.format.clone(),
            status: d.status,
            title: d.title.clone(),
            creator: text(&d.creator),
            year: d.year.map(|y| y.to_string()).unwrap_or_default(),
            label_or_studio: text(&d.label_or_studio),
            barcode: text(&d.barcode),
            price: d.price_minor.map(|p| format_price(p, None)).unwrap_or_default(),
            currency: text(&d.currency),
            url: text(&d.url),
            cover_path: text(&d.cover_path),
            notes: text(&d.notes),
            external_id: d.external_id.clone(),
            error: None,
            confirm_delete: false,
            busy: false,
            original_cover: d.cover_path.clone(),
        }
    }

    /// Fills the fields from a MusicBrainz release. Status, price, link and notes stay as they are.
    pub fn apply_candidate(&mut self, c: &Candidate) {
        self.title = c.title.clone();
        self.creator = c.artist.clone();
        self.year = c.year.map(|y| y.to_string()).unwrap_or_default();
        self.label_or_studio = c.label.clone().unwrap_or_default();
        if let Some(b) = &c.barcode {
            self.barcode = b.clone();
        }
        self.external_id = Some(c.mbid.clone());
        if let Some(url) = c.cover_url() {
            self.cover_path = url;
        }
        self.error = None;
    }

    /// Fills the fields from a TMDB movie or series. The director is not part of a search
    /// result, so it is left alone, as are format, status, price, link and notes.
    pub fn apply_tmdb(&mut self, c: &tmdb::Candidate) {
        self.title = c.title.clone();
        self.year = c.year.map(|y| y.to_string()).unwrap_or_default();
        self.external_id = Some(c.external_id());
        if let Some(url) = c.cover_url() {
            self.cover_path = url;
        }
        self.error = None;
    }

    /// Fills the fields from an Open Library work. The year is the first publication year (the
    /// search returns works, not editions) and the publisher is not known, so the publisher,
    /// format, status, price, link and notes stay as they are.
    pub fn apply_openlibrary(&mut self, c: &openlibrary::Candidate) {
        self.title = c.title.clone();
        self.creator = c.authors.clone();
        self.year = c.first_year.map(|y| y.to_string()).unwrap_or_default();
        if let Some(isbn) = &c.isbn {
            self.barcode = isbn.clone(); // normalized: no spaces or hyphens
        }
        if let Some(id) = c.external_id() {
            self.external_id = Some(id);
        }
        if let Some(url) = c.cover_url() {
            self.cover_path = url;
        }
        self.error = None;
    }

    /// Validates the text fields and builds the data to store.
    pub fn to_data(&self) -> Result<ItemData, String> {
        let title = self.title.trim();
        if title.is_empty() {
            return Err(tr(Msg::TitleEmpty).into());
        }
        let year = match self.year.trim() {
            "" => None,
            y => Some(y.parse::<i32>().map_err(|_| tr(Msg::YearInvalid).to_string())?),
        };
        let price_minor = parse_price(&self.price)?;
        let currency = opt(&self.currency).map(|c| c.to_uppercase());
        if price_minor.is_some() && currency.is_none() {
            return Err(tr(Msg::CurrencyRequired).into());
        }
        Ok(ItemData {
            category: self.category,
            format: self.format.clone(),
            status: self.status,
            title: title.to_string(),
            creator: opt(&self.creator),
            year,
            label_or_studio: opt(&self.label_or_studio),
            barcode: opt(&self.barcode),
            price_minor,
            currency,
            url: opt(&self.url),
            cover_path: opt(&self.cover_path),
            external_id: self.external_id.clone(),
            notes: opt(&self.notes),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_prices() {
        assert_eq!(parse_price("").unwrap(), None);
        assert_eq!(parse_price("  ").unwrap(), None);
        assert_eq!(parse_price("12").unwrap(), Some(1200));
        assert_eq!(parse_price("12.99").unwrap(), Some(1299));
        assert_eq!(parse_price("12,5").unwrap(), Some(1250));
        assert_eq!(parse_price(".5").unwrap(), Some(50));
        assert_eq!(parse_price("0.07").unwrap(), Some(7));
    }

    #[test]
    fn rejects_bad_prices() {
        for s in ["abc", "1.234", "-5", "1.2.3", ".", "1,299.00", "99999999999999999999"] {
            assert!(parse_price(s).is_err(), "{s} should be rejected");
        }
    }

    #[test]
    fn formats_prices() {
        assert_eq!(format_price(1999, Some("EUR")), "19.99 EUR");
        assert_eq!(format_price(5, None), "0.05");
        assert_eq!(format_price(1200, Some("")), "12.00");
    }

    #[test]
    fn form_round_trip() {
        let mut f = Form::new(Category::Movie);
        f.title = "  Heat ".into();
        f.price = "14,90".into();
        f.currency = "eur".into();
        f.year = "1995".into();
        let d = f.to_data().unwrap();
        assert_eq!(d.title, "Heat");
        assert_eq!(d.price_minor, Some(1490));
        assert_eq!(d.currency.as_deref(), Some("EUR"));
        assert_eq!(d.year, Some(1995));
        assert_eq!(d.format, Format::Dvd);
        let item = Item { id: 1, added_at: String::new(), data: d };
        assert_eq!(Form::from_item(&item).price, "14.90");
    }

    #[test]
    fn applies_candidate() {
        let c = Candidate {
            mbid: "76df3287-6cda-33eb-8e9a-044b5e15ffdd".into(),
            title: "Crazy World".into(),
            artist: "Scorpions".into(),
            year: Some(1990),
            label: Some("Vertigo".into()),
            barcode: None,
            country: None,
            formats: "CD".into(),
        };
        let mut f = Form::new(Category::Music);
        f.barcode = "123".into();
        f.price = "14".into();
        f.apply_candidate(&c);
        assert_eq!((f.title.as_str(), f.creator.as_str(), f.year.as_str()), ("Crazy World", "Scorpions", "1990"));
        assert_eq!(f.barcode, "123"); // kept: the release has none
        assert_eq!(f.price, "14");
        assert!(f.cover_path.starts_with("https://coverartarchive.org/release/76df"));
        assert_eq!(f.to_data().unwrap().external_id.as_deref(), Some(c.mbid.as_str()));
    }

    #[test]
    fn applies_tmdb() {
        let c = tmdb::Candidate {
            id: 949,
            kind: tmdb::Kind::Movie,
            title: "Heat".into(),
            original_title: None,
            year: Some(1995),
            poster_path: Some("/a.jpg".into()),
        };
        let mut f = Form::new(Category::Movie);
        f.creator = "Michael Mann".into();
        f.apply_tmdb(&c);
        assert_eq!((f.title.as_str(), f.year.as_str(), f.creator.as_str()), ("Heat", "1995", "Michael Mann"));
        assert_eq!(f.cover_path, "https://image.tmdb.org/t/p/w500/a.jpg");
        assert_eq!(f.external_id.as_deref(), Some("tmdb:movie:949"));
    }

    #[test]
    fn applies_openlibrary() {
        let c = openlibrary::Candidate {
            work_id: Some("OL893415W".into()),
            title: "Dune".into(),
            authors: "Frank Herbert".into(),
            first_year: Some(1965),
            cover_id: Some(11481354),
            isbn: Some("9780441172719".into()),
        };
        let mut f = Form::new(Category::Book);
        assert_eq!(f.format, Format::Hardcover);
        f.barcode = "978-0-441-17271-9".into();
        f.label_or_studio = "Ace".into();
        f.price = "18".into();
        f.apply_openlibrary(&c);
        assert_eq!((f.title.as_str(), f.creator.as_str(), f.year.as_str()), ("Dune", "Frank Herbert", "1965"));
        assert_eq!(f.barcode, "9780441172719");
        assert_eq!((f.label_or_studio.as_str(), f.price.as_str()), ("Ace", "18")); // untouched
        assert_eq!(f.cover_path, "https://covers.openlibrary.org/b/isbn/9780441172719-L.jpg?default=false");
        let d = f.to_data().unwrap();
        assert_eq!(d.category, Category::Book);
        assert_eq!(d.external_id.as_deref(), Some("openlibrary:OL893415W"));

        // A work without an id keeps the id the form already had.
        let mut g = Form::new(Category::Book);
        g.external_id = Some("openlibrary:OL1W".into());
        g.apply_openlibrary(&openlibrary::Candidate { work_id: None, isbn: None, cover_id: None, ..c });
        assert_eq!(g.external_id.as_deref(), Some("openlibrary:OL1W"));
        assert_eq!(g.cover_path, "");
    }

    #[test]
    fn form_validation() {
        let mut f = Form::new(Category::Music);
        assert!(f.to_data().is_err()); // empty title
        f.title = "X".into();
        f.year = "19x5".into();
        assert!(f.to_data().is_err());
        f.year.clear();
        f.price = "9.99".into();
        f.currency.clear();
        assert!(f.to_data().is_err()); // price without currency
    }

    #[test]
    fn currency_list_has_default_and_valid_codes() {
        assert!(CURRENCIES.contains(&DEFAULT_CURRENCY));
        assert!(CURRENCIES.iter().all(|c| c.len() == 3 && c.chars().all(|ch| ch.is_ascii_uppercase())));
    }
}
