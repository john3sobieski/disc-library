#![allow(dead_code)] // Used by the UI from stage 2.

use std::path::Path;

use rusqlite::{params, types::Type, Connection, OptionalExtension, Row};

use crate::models::{Category, Format, Item, ItemData, Status};

/// Schema migrations. Index + 1 is the schema version stored in `PRAGMA user_version`.
/// Never edit an applied migration, append a new one instead.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE items (
        id              INTEGER PRIMARY KEY,
        category        TEXT NOT NULL CHECK (category IN ('music', 'movie')),
        format          TEXT NOT NULL,
        status          TEXT NOT NULL CHECK (status IN ('owned', 'wishlist')),
        title           TEXT NOT NULL,
        creator         TEXT,
        year            INTEGER,
        label_or_studio TEXT,
        barcode         TEXT,
        price_minor     INTEGER,
        currency        TEXT,
        url             TEXT,
        cover_path      TEXT,
        external_id     TEXT,
        notes           TEXT,
        added_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    );
    CREATE INDEX idx_items_category_status ON items (category, status);",
];

const COLUMNS: &str = "id, category, format, status, title, creator, year, label_or_studio, \
                       barcode, price_minor, currency, url, cover_path, external_id, notes, added_at";

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("database schema version {found} is newer than this app supports ({supported})")]
    SchemaTooNew { found: u32, supported: u32 },
    #[error("item {0} not found")]
    NotFound(i64),
    #[error("title must not be empty")]
    EmptyTitle,
}

pub type Result<T> = std::result::Result<T, DbError>;

/// Brings the schema up to the latest version, one transaction per migration.
fn migrate(conn: &mut Connection) -> Result<()> {
    let current: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let latest = MIGRATIONS.len() as u32;
    if current > latest {
        return Err(DbError::SchemaTooNew { found: current, supported: latest });
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))?;
        tx.commit()?;
    }
    Ok(())
}

fn bad_value(col: usize, what: &str, value: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        col,
        Type::Text,
        format!("unknown {what} value: {value:?}").into(),
    )
}

fn row_to_item(row: &Row) -> rusqlite::Result<Item> {
    let category: String = row.get(1)?;
    let format: String = row.get(2)?;
    let status: String = row.get(3)?;
    Ok(Item {
        id: row.get(0)?,
        added_at: row.get(15)?,
        data: ItemData {
            category: Category::parse(&category).ok_or_else(|| bad_value(1, "category", &category))?,
            format: Format::parse(&format),
            status: Status::parse(&status).ok_or_else(|| bad_value(3, "status", &status))?,
            title: row.get(4)?,
            creator: row.get(5)?,
            year: row.get(6)?,
            label_or_studio: row.get(7)?,
            barcode: row.get(8)?,
            price_minor: row.get(9)?,
            currency: row.get(10)?,
            url: row.get(11)?,
            cover_path: row.get(12)?,
            external_id: row.get(13)?,
            notes: row.get(14)?,
        },
    })
}

fn check_title(data: &ItemData) -> Result<()> {
    if data.title.trim().is_empty() {
        return Err(DbError::EmptyTitle);
    }
    Ok(())
}

/// SQLite storage for the collection. All SQL lives here.
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Opens (or creates) the database file and migrates it to the latest schema.
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    /// Inserts a new item and returns its id.
    pub fn insert(&self, data: &ItemData) -> Result<i64> {
        check_title(data)?;
        self.conn.execute(
            "INSERT INTO items (category, format, status, title, creator, year, label_or_studio,
                                barcode, price_minor, currency, url, cover_path, external_id, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                data.category.as_str(),
                data.format.as_str(),
                data.status.as_str(),
                data.title,
                data.creator,
                data.year,
                data.label_or_studio,
                data.barcode,
                data.price_minor,
                data.currency,
                data.url,
                data.cover_path,
                data.external_id,
                data.notes,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn get(&self, id: i64) -> Result<Option<Item>> {
        let sql = format!("SELECT {COLUMNS} FROM items WHERE id = ?1");
        Ok(self.conn.query_row(&sql, [id], row_to_item).optional()?)
    }

    /// Lists items, newest first, optionally filtered by category and/or status.
    pub fn list(&self, category: Option<Category>, status: Option<Status>) -> Result<Vec<Item>> {
        let sql = format!(
            "SELECT {COLUMNS} FROM items
             WHERE (?1 IS NULL OR category = ?1) AND (?2 IS NULL OR status = ?2)
             ORDER BY added_at DESC, id DESC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(
            params![category.map(Category::as_str), status.map(Status::as_str)],
            row_to_item,
        )?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Overwrites all editable fields of an item. `added_at` is kept.
    pub fn update(&self, id: i64, data: &ItemData) -> Result<()> {
        check_title(data)?;
        let changed = self.conn.execute(
            "UPDATE items SET category = ?1, format = ?2, status = ?3, title = ?4, creator = ?5,
                    year = ?6, label_or_studio = ?7, barcode = ?8, price_minor = ?9, currency = ?10,
                    url = ?11, cover_path = ?12, external_id = ?13, notes = ?14
             WHERE id = ?15",
            params![
                data.category.as_str(),
                data.format.as_str(),
                data.status.as_str(),
                data.title,
                data.creator,
                data.year,
                data.label_or_studio,
                data.barcode,
                data.price_minor,
                data.currency,
                data.url,
                data.cover_path,
                data.external_id,
                data.notes,
                id,
            ],
        )?;
        if changed == 0 {
            return Err(DbError::NotFound(id));
        }
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        let changed = self.conn.execute("DELETE FROM items WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(DbError::NotFound(id));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_item() -> ItemData {
        ItemData {
            category: Category::Movie,
            format: Format::BluRay,
            status: Status::Wishlist,
            title: "Blade Runner".into(),
            creator: Some("Ridley Scott".into()),
            year: Some(1982),
            label_or_studio: Some("Warner".into()),
            barcode: Some("7321950000000".into()),
            price_minor: Some(1999),
            currency: Some("EUR".into()),
            url: Some("https://example.com/item".into()),
            cover_path: Some("covers/1.jpg".into()),
            external_id: Some("78".into()),
            notes: Some("Final Cut".into()),
        }
    }

    fn titled(title: &str, category: Category, status: Status) -> ItemData {
        ItemData { title: title.into(), category, status, ..ItemData::default() }
    }

    #[test]
    fn fresh_db_has_latest_schema_version() {
        let db = Database::open_in_memory().unwrap();
        let v: u32 = db.conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, MIGRATIONS.len() as u32);
    }

    #[test]
    fn migrate_is_idempotent_and_keeps_data() {
        let mut db = Database::open_in_memory().unwrap();
        let id = db.insert(&full_item()).unwrap();
        migrate(&mut db.conn).unwrap();
        assert!(db.get(id).unwrap().is_some());
    }

    #[test]
    fn rejects_newer_schema() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA user_version = 999").unwrap();
        let err = migrate(&mut conn).unwrap_err();
        assert!(matches!(err, DbError::SchemaTooNew { found: 999, .. }));
    }

    #[test]
    fn insert_get_roundtrip_all_fields() {
        let db = Database::open_in_memory().unwrap();
        let data = full_item();
        let id = db.insert(&data).unwrap();
        let item = db.get(id).unwrap().unwrap();
        assert_eq!(item.id, id);
        assert_eq!(item.data, data);
    }

    #[test]
    fn optional_fields_roundtrip_as_none() {
        let db = Database::open_in_memory().unwrap();
        let data = titled("Untitled", Category::Music, Status::Owned);
        let id = db.insert(&data).unwrap();
        assert_eq!(db.get(id).unwrap().unwrap().data, data);
    }

    #[test]
    fn added_at_is_iso_8601_utc() {
        let db = Database::open_in_memory().unwrap();
        let id = db.insert(&full_item()).unwrap();
        let at = db.get(id).unwrap().unwrap().added_at;
        // e.g. 2026-12-08T19:10:00Z
        assert_eq!(at.len(), 20);
        assert_eq!(&at[10..11], "T");
        assert!(at.ends_with('Z'));
    }

    #[test]
    fn unknown_format_is_kept_as_other() {
        let db = Database::open_in_memory().unwrap();
        let data = ItemData { format: Format::Other("SACD".into()), ..full_item() };
        let id = db.insert(&data).unwrap();
        assert_eq!(db.get(id).unwrap().unwrap().data.format, Format::Other("SACD".into()));
    }

    #[test]
    fn get_missing_returns_none() {
        let db = Database::open_in_memory().unwrap();
        assert!(db.get(42).unwrap().is_none());
    }

    #[test]
    fn list_filters_and_orders_newest_first() {
        let db = Database::open_in_memory().unwrap();
        let a = db.insert(&titled("A", Category::Music, Status::Owned)).unwrap();
        let b = db.insert(&titled("B", Category::Music, Status::Wishlist)).unwrap();
        let c = db.insert(&titled("C", Category::Movie, Status::Owned)).unwrap();

        let ids = |items: Vec<Item>| items.into_iter().map(|i| i.id).collect::<Vec<_>>();
        // Same-second inserts tie on added_at, so the id DESC tiebreak decides.
        assert_eq!(ids(db.list(None, None).unwrap()), vec![c, b, a]);
        assert_eq!(ids(db.list(Some(Category::Music), None).unwrap()), vec![b, a]);
        assert_eq!(ids(db.list(None, Some(Status::Owned)).unwrap()), vec![c, a]);
        assert_eq!(ids(db.list(Some(Category::Music), Some(Status::Wishlist)).unwrap()), vec![b]);
    }

    #[test]
    fn update_overwrites_fields_and_keeps_added_at() {
        let db = Database::open_in_memory().unwrap();
        let id = db.insert(&full_item()).unwrap();
        let before = db.get(id).unwrap().unwrap();

        let changed = ItemData { status: Status::Owned, price_minor: None, notes: None, ..full_item() };
        db.update(id, &changed).unwrap();

        let after = db.get(id).unwrap().unwrap();
        assert_eq!(after.data, changed);
        assert_eq!(after.added_at, before.added_at);
    }

    #[test]
    fn update_and_delete_missing_return_not_found() {
        let db = Database::open_in_memory().unwrap();
        assert!(matches!(db.update(7, &full_item()), Err(DbError::NotFound(7))));
        assert!(matches!(db.delete(7), Err(DbError::NotFound(7))));
    }

    #[test]
    fn delete_removes_item() {
        let db = Database::open_in_memory().unwrap();
        let id = db.insert(&full_item()).unwrap();
        db.delete(id).unwrap();
        assert!(db.get(id).unwrap().is_none());
    }

    #[test]
    fn empty_title_is_rejected() {
        let db = Database::open_in_memory().unwrap();
        let blank = titled("   ", Category::Music, Status::Owned);
        assert!(matches!(db.insert(&blank), Err(DbError::EmptyTitle)));
        let id = db.insert(&full_item()).unwrap();
        assert!(matches!(db.update(id, &blank), Err(DbError::EmptyTitle)));
    }

    #[test]
    fn check_constraint_rejects_bad_category() {
        let db = Database::open_in_memory().unwrap();
        let res = db.conn.execute(
            "INSERT INTO items (category, format, status, title) VALUES ('book', 'CD', 'owned', 'x')",
            [],
        );
        assert!(res.is_err());
    }

    #[test]
    fn file_database_persists_between_opens() {
        let path = std::env::temp_dir().join(format!("disc_library_test_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let id = Database::open(&path).unwrap().insert(&full_item()).unwrap();
        let item = Database::open(&path).unwrap().get(id).unwrap().unwrap();
        assert_eq!(item.data, full_item());
        let _ = std::fs::remove_file(&path);
    }
}
