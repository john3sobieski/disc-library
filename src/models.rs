#![allow(dead_code)] // Used by the UI from stage 2.

/// What kind of media an item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Category {
    #[default]
    Music,
    Movie,
    Book,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Music => "music",
            Category::Movie => "movie",
            Category::Book => "book",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "music" => Some(Category::Music),
            "movie" => Some(Category::Movie),
            "book" => Some(Category::Book),
            _ => None,
        }
    }
}

/// Whether the item is in the collection or only wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Owned,
    Wishlist,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Owned => "owned",
            Status::Wishlist => "wishlist",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "owned" => Some(Status::Owned),
            "wishlist" => Some(Status::Wishlist),
            _ => None,
        }
    }
}

/// Media format (disc or book binding). Unknown strings are kept as `Other`, so the list is extensible.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Cd,
    Dvd,
    BluRay,
    Uhd4k,
    Hardcover,
    Paperback,
    Other(String),
}

impl Format {
    pub fn as_str(&self) -> &str {
        match self {
            Format::Cd => "CD",
            Format::Dvd => "DVD",
            Format::BluRay => "Blu-ray",
            Format::Uhd4k => "4K UHD",
            Format::Hardcover => "Hardcover",
            Format::Paperback => "Paperback",
            Format::Other(s) => s,
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "CD" => Format::Cd,
            "DVD" => Format::Dvd,
            "Blu-ray" => Format::BluRay,
            "4K UHD" => Format::Uhd4k,
            "Hardcover" => Format::Hardcover,
            "Paperback" => Format::Paperback,
            other => Format::Other(other.to_string()),
        }
    }
}

/// Editable fields of an item (everything except `id` and `added_at`).
/// The UI form edits this; `price_minor` is in minor units (cents), no floats.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ItemData {
    pub category: Category,
    pub format: Format,
    pub status: Status,
    pub title: String,
    pub creator: Option<String>,
    pub year: Option<i32>,
    pub label_or_studio: Option<String>,
    pub barcode: Option<String>,
    pub price_minor: Option<i64>,
    pub currency: Option<String>,
    pub url: Option<String>,
    pub cover_path: Option<String>,
    pub external_id: Option<String>,
    pub notes: Option<String>,
}

/// A stored item: database-assigned fields plus the editable data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: i64,
    /// ISO 8601, UTC, set by the database on insert.
    pub added_at: String,
    pub data: ItemData,
}
