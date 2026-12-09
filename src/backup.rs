//! Backup and restore. A backup is one ZIP: `items.json` plus the cover images
//! under `covers/`. Import only adds items: nothing already in the library is changed.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::covers;
use crate::models::{Category, Format, Item, ItemData, Status};

const APP_ID: &str = "disc-library";
/// Bump when the file layout changes; older files must stay importable.
const FORMAT_VERSION: i64 = 1;
const JSON_NAME: &str = "items.json";
const COVER_PREFIX: &str = "covers/";
/// Upper bound for `items.json` (a ZIP can claim any size, so reads are capped).
const MAX_JSON_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug)]
pub struct ExportReport {
    pub items: usize,
    pub covers: usize,
    /// Items that have a cover in the database but no readable image file.
    pub covers_missing: usize,
}

/// Items ready to be inserted, plus what was left out and why.
#[derive(Debug)]
pub struct ImportPlan {
    /// `(data, added_at)` in insertion order (oldest first).
    pub new_items: Vec<(ItemData, Option<String>)>,
    pub duplicates: usize,
    pub invalid: usize,
    pub covers_missing: usize,
}

impl ImportPlan {
    /// Deletes the cover files this plan stored, e.g. when the database insert failed.
    pub fn discard_covers(&self, covers_dir: &Path) {
        for (data, _) in &self.new_items {
            if let Some(name) = data.cover_path.as_deref().and_then(|p| p.strip_prefix(COVER_PREFIX)) {
                let _ = fs::remove_file(covers_dir.join(name));
            }
        }
    }
}

/// Writes a backup ZIP. `resolve` turns a stored cover path into a file path.
/// The file appears under its final name only when it is complete.
pub fn export_to(
    path: &Path,
    items: &[Item],
    exported_at: &str,
    resolve: &dyn Fn(&str) -> PathBuf,
) -> Result<ExportReport, String> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".part");
    let tmp = PathBuf::from(tmp);
    let result = write_zip(&tmp, items, exported_at, resolve).and_then(|report| {
        fs::rename(&tmp, path).map_err(|e| format!("Cannot save backup: {e}"))?;
        Ok(report)
    });
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn write_zip(
    path: &Path,
    items: &[Item],
    exported_at: &str,
    resolve: &dyn Fn(&str) -> PathBuf,
) -> Result<ExportReport, String> {
    let fail = |e: &dyn std::fmt::Display| format!("Cannot write backup: {e}");
    let file = File::create(path).map_err(|e| fail(&e))?;
    let mut zip = ZipWriter::new(BufWriter::new(file));
    // Covers are JPEG/PNG already, so compressing them again only costs time.
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let (mut cover_count, mut covers_missing) = (0, 0);
    let mut entries = Vec::with_capacity(items.len());
    for item in items {
        let d = &item.data;
        let mut cover_entry: Option<String> = None;
        if let Some(stored_path) = &d.cover_path {
            match read_limited(&resolve(stored_path)).ok().and_then(|b| covers::extension_by_magic(&b).map(|e| (b, e))) {
                Some((bytes, ext)) => {
                    let name = format!("{COVER_PREFIX}item-{}.{ext}", item.id);
                    zip.start_file(name.as_str(), stored).map_err(|e| fail(&e))?;
                    zip.write_all(&bytes).map_err(|e| fail(&e))?;
                    cover_entry = Some(name);
                    cover_count += 1;
                }
                None => covers_missing += 1,
            }
        }
        entries.push(json!({
            "category": d.category.as_str(),
            "format": d.format.as_str(),
            "status": d.status.as_str(),
            "title": d.title,
            "creator": d.creator,
            "year": d.year,
            "label_or_studio": d.label_or_studio,
            "barcode": d.barcode,
            "price_minor": d.price_minor,
            "currency": d.currency,
            "url": d.url,
            "external_id": d.external_id,
            "notes": d.notes,
            "added_at": item.added_at,
            "cover": cover_entry,
        }));
    }

    let doc = json!({
        "app": APP_ID,
        "format_version": FORMAT_VERSION,
        "exported_at": exported_at,
        "items": entries,
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| fail(&e))?;
    zip.start_file(JSON_NAME, deflated).map_err(|e| fail(&e))?;
    zip.write_all(text.as_bytes()).map_err(|e| fail(&e))?;
    let mut out = zip.finish().map_err(|e| fail(&e))?;
    out.flush().map_err(|e| fail(&e))?;
    Ok(ExportReport { items: items.len(), covers: cover_count, covers_missing })
}

/// Reads a whole file, refusing anything above the cover size limit.
fn read_limited(path: &Path) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    File::open(path)
        .and_then(|f| f.take(covers::MAX_BYTES + 1).read_to_end(&mut buf))
        .map_err(|e| e.to_string())?;
    if buf.len() as u64 > covers::MAX_BYTES {
        return Err("too large".into());
    }
    Ok(buf)
}

/// Reads a backup and prepares what to add. Items already in the library (`existing`) are skipped.
/// Cover images of the new items are copied into `covers_dir`; nothing else is written.
pub fn plan_import(path: &Path, existing: &[Item], covers_dir: &Path) -> Result<ImportPlan, String> {
    let file = File::open(path).map_err(|e| format!("Cannot open the file: {e}"))?;
    let mut archive = ZipArchive::new(BufReader::new(file))
        .map_err(|_| "This is not a Disc Library backup (not a ZIP archive)".to_string())?;

    let mut json_bytes = Vec::new();
    archive
        .by_name(JSON_NAME)
        .map_err(|_| format!("This is not a Disc Library backup ({JSON_NAME} is missing)"))?
        .take(MAX_JSON_BYTES + 1)
        .read_to_end(&mut json_bytes)
        .map_err(|e| format!("Cannot read {JSON_NAME}: {e}"))?;
    if json_bytes.len() as u64 > MAX_JSON_BYTES {
        return Err(format!("{JSON_NAME} is too large"));
    }
    let doc: Value = serde_json::from_slice(&json_bytes).map_err(|e| format!("{JSON_NAME} is damaged: {e}"))?;
    if doc.get("app").and_then(Value::as_str) != Some(APP_ID) {
        return Err("This is not a Disc Library backup".into());
    }
    match doc.get("format_version").and_then(Value::as_i64) {
        Some(v) if v > FORMAT_VERSION => {
            return Err("This backup was made by a newer version of the app. Update the app first".into())
        }
        Some(v) if v >= 1 => {}
        _ => return Err(format!("{JSON_NAME} has no valid format version")),
    }
    let entries = doc
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{JSON_NAME} has no item list"))?;

    let known: HashSet<String> = existing.iter().map(|i| dedupe_key(&i.data, Some(&i.added_at))).collect();
    let mut plan = ImportPlan { new_items: Vec::new(), duplicates: 0, invalid: 0, covers_missing: 0 };
    for entry in entries {
        let Some((mut data, added_at, cover_entry)) = parse_item(entry) else {
            plan.invalid += 1;
            continue;
        };
        if known.contains(&dedupe_key(&data, added_at.as_deref())) {
            plan.duplicates += 1;
            continue;
        }
        if let Some(name) = cover_entry {
            match read_cover(&mut archive, &name).and_then(|bytes| covers::store_in(covers_dir, &bytes)) {
                Ok(stored) => data.cover_path = Some(stored),
                Err(_) => plan.covers_missing += 1,
            }
        }
        plan.new_items.push((data, added_at));
    }
    // The file lists newest first; insert oldest first so ids follow the original order.
    plan.new_items.reverse();
    Ok(plan)
}

/// Reads one cover from the ZIP by exact entry name (never extracted to disk by name).
fn read_cover(archive: &mut ZipArchive<BufReader<File>>, name: &str) -> Result<Vec<u8>, String> {
    if !name.starts_with(COVER_PREFIX) {
        return Err("bad cover name".into());
    }
    let mut buf = Vec::new();
    archive
        .by_name(name)
        .map_err(|e| e.to_string())?
        .take(covers::MAX_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() as u64 > covers::MAX_BYTES {
        return Err("cover too large".into());
    }
    Ok(buf)
}

/// Identity of an item for skipping duplicates. Prices, status and notes are left out on purpose,
/// so an item edited after the backup is not added a second time.
fn dedupe_key(d: &ItemData, added_at: Option<&str>) -> String {
    [
        d.category.as_str().to_string(),
        d.format.as_str().to_string(),
        d.title.trim().to_lowercase(),
        d.creator.clone().unwrap_or_default().trim().to_lowercase(),
        d.year.map(|y| y.to_string()).unwrap_or_default(),
        added_at.unwrap_or_default().to_string(),
    ]
    .join("\u{1f}")
}

/// `YYYY-MM-DDTHH:MM:SSZ`, the form the database writes.
fn valid_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 20
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'Z',
            _ => c.is_ascii_digit(),
        })
}

/// Optional text field: missing, null or blank is `None`, a non-string is an error.
fn opt_text(obj: &Map<String, Value>, key: &str) -> Result<Option<String>, ()> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok((!s.trim().is_empty()).then(|| s.clone())),
        Some(_) => Err(()),
    }
}

/// Returns the item data, its `added_at` and the cover entry name, or `None` if the entry is unusable.
fn parse_item(entry: &Value) -> Option<(ItemData, Option<String>, Option<String>)> {
    let obj = entry.as_object()?;
    let title = obj.get("title")?.as_str()?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let category = Category::parse(obj.get("category")?.as_str()?)?;
    let status = Status::parse(obj.get("status")?.as_str()?)?;
    let format = obj.get("format")?.as_str()?.trim();
    if format.is_empty() {
        return None;
    }
    let year = match obj.get("year") {
        None | Some(Value::Null) => None,
        Some(v) => Some(i32::try_from(v.as_i64()?).ok()?),
    };
    let price_minor = match obj.get("price_minor") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_i64().filter(|p| *p >= 0)?),
    };
    let data = ItemData {
        category,
        format: Format::parse(format),
        status,
        title,
        creator: opt_text(obj, "creator").ok()?,
        year,
        label_or_studio: opt_text(obj, "label_or_studio").ok()?,
        barcode: opt_text(obj, "barcode").ok()?,
        price_minor,
        currency: opt_text(obj, "currency").ok()?,
        url: opt_text(obj, "url").ok()?,
        cover_path: None,
        external_id: opt_text(obj, "external_id").ok()?,
        notes: opt_text(obj, "notes").ok()?,
    };
    let added_at = opt_text(obj, "added_at").ok()?.filter(|s| valid_timestamp(s));
    let cover = opt_text(obj, "cover").ok()?;
    Some((data, added_at, cover))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];

    fn fresh_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("disc-library-test-backup-{name}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn item(id: i64, title: &str, cover: Option<&str>) -> Item {
        Item {
            id,
            added_at: format!("2026-12-0{id}T10:00:00Z"),
            data: ItemData {
                category: Category::Movie,
                format: Format::BluRay,
                status: Status::Wishlist,
                title: title.into(),
                creator: Some("Someone".into()),
                year: Some(1999),
                label_or_studio: Some("Studio".into()),
                barcode: Some("123".into()),
                price_minor: Some(1999),
                currency: Some("EUR".into()),
                url: Some("https://example.com".into()),
                cover_path: cover.map(String::from),
                external_id: Some("tmdb:movie:1".into()),
                notes: Some("note".into()),
            },
        }
    }

    /// Builds a ZIP by hand to test hostile or broken files.
    fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in entries {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    fn items_json(items: &str) -> String {
        format!(r#"{{"app":"disc-library","format_version":1,"items":{items}}}"#)
    }

    #[test]
    fn round_trip_keeps_fields_dates_and_covers() {
        let dir = fresh_dir("round-trip");
        fs::write(dir.join("a.png"), PNG).unwrap();
        let items = vec![item(2, "Second", Some("a.png")), item(1, "First", None)];
        let zip_path = dir.join("backup.zip");
        let report = export_to(&zip_path, &items, "2026-12-09T12:00:00Z", &|p| dir.join(p)).unwrap();
        assert_eq!((report.items, report.covers, report.covers_missing), (2, 1, 0));
        assert!(!dir.join("backup.zip.part").exists());

        let dest = dir.join("restored-covers");
        let plan = plan_import(&zip_path, &[], &dest).unwrap();
        assert_eq!((plan.duplicates, plan.invalid, plan.covers_missing), (0, 0, 0));
        // Oldest first: "First" (id 1) before "Second" (id 2).
        assert_eq!(plan.new_items[0].0.title, "First");
        assert_eq!(plan.new_items[0].1.as_deref(), Some("2026-12-01T10:00:00Z"));
        let second = &plan.new_items[1].0;
        let cover = second.cover_path.clone().unwrap();
        assert!(cover.starts_with("covers/"));
        assert_eq!(fs::read(dest.join(cover.strip_prefix("covers/").unwrap())).unwrap(), PNG);
        let mut expected = items[0].data.clone();
        expected.cover_path = Some(cover);
        assert_eq!(*second, expected);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn second_import_of_same_backup_adds_nothing() {
        let dir = fresh_dir("dedupe");
        fs::write(dir.join("a.png"), PNG).unwrap();
        let items = vec![item(1, "One", Some("a.png"))];
        let zip_path = dir.join("backup.zip");
        export_to(&zip_path, &items, "2026-12-09T12:00:00Z", &|p| dir.join(p)).unwrap();
        // The library already holds the item, even after its price and status were edited.
        let mut existing = items.clone();
        existing[0].data.price_minor = Some(5);
        existing[0].data.status = Status::Owned;
        let dest = dir.join("covers");
        let plan = plan_import(&zip_path, &existing, &dest).unwrap();
        assert_eq!((plan.new_items.len(), plan.duplicates), (0, 1));
        assert!(!dest.exists(), "no cover must be stored for a skipped duplicate");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_cover_file_is_counted_on_export() {
        let dir = fresh_dir("missing-cover");
        let items = vec![item(1, "One", Some("nope.png"))];
        let zip_path = dir.join("backup.zip");
        let report = export_to(&zip_path, &items, "2026-12-09T12:00:00Z", &|p| dir.join(p)).unwrap();
        assert_eq!((report.covers, report.covers_missing), (0, 1));
        let plan = plan_import(&zip_path, &[], &dir.join("c")).unwrap();
        assert_eq!(plan.new_items[0].0.cover_path, None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_files_that_are_not_backups() {
        let dir = fresh_dir("reject");
        let c = dir.join("c");
        let not_zip = dir.join("a.zip");
        fs::write(&not_zip, b"hello").unwrap();
        assert!(plan_import(&not_zip, &[], &c).unwrap_err().contains("not a ZIP"));

        let no_json = dir.join("b.zip");
        make_zip(&no_json, &[("readme.txt", b"x")]);
        assert!(plan_import(&no_json, &[], &c).unwrap_err().contains("missing"));

        let other_app = dir.join("c.zip");
        make_zip(&other_app, &[(JSON_NAME, br#"{"app":"x","format_version":1,"items":[]}"#)]);
        assert!(plan_import(&other_app, &[], &c).is_err());

        let newer = dir.join("d.zip");
        make_zip(&newer, &[(JSON_NAME, br#"{"app":"disc-library","format_version":99,"items":[]}"#)]);
        assert!(plan_import(&newer, &[], &c).unwrap_err().contains("newer"));

        let broken = dir.join("e.zip");
        make_zip(&broken, &[(JSON_NAME, b"{not json")]);
        assert!(plan_import(&broken, &[], &c).unwrap_err().contains("damaged"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bad_entries_are_skipped_and_good_ones_kept() {
        let dir = fresh_dir("invalid");
        let json = items_json(
            r#"[
              {"category":"music","format":"CD","status":"owned","title":"Good"},
              {"category":"game","format":"CD","status":"owned","title":"Bad category"},
              {"category":"music","format":"CD","status":"owned","title":"   "},
              {"category":"music","format":"CD","status":"owned","title":"Negative","price_minor":-5},
              {"category":"music","format":"CD","status":"owned","title":"Float price","price_minor":1.5},
              {"category":"music","format":"CD","status":"owned","title":"Huge year","year":99999999999},
              {"category":"music","format":"CD","status":"owned","title":"Text notes","notes":5},
              "not an object"
            ]"#,
        );
        let zip_path = dir.join("b.zip");
        make_zip(&zip_path, &[(JSON_NAME, json.as_bytes())]);
        let plan = plan_import(&zip_path, &[], &dir.join("c")).unwrap();
        assert_eq!(plan.new_items.len(), 1);
        assert_eq!(plan.invalid, 7);
        assert_eq!(plan.new_items[0].0.title, "Good");
        assert_eq!(plan.new_items[0].1, None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hostile_cover_references_are_ignored() {
        let dir = fresh_dir("hostile");
        let json = items_json(
            r#"[
              {"category":"music","format":"CD","status":"owned","title":"A","cover":"covers/../../evil.png"},
              {"category":"music","format":"CD","status":"owned","title":"B","cover":"/etc/passwd"},
              {"category":"music","format":"CD","status":"owned","title":"C","cover":"covers/text.png"},
              {"category":"music","format":"CD","status":"owned","title":"D","cover":"covers/absent.png"}
            ]"#,
        );
        let zip_path = dir.join("b.zip");
        make_zip(&zip_path, &[(JSON_NAME, json.as_bytes()), ("covers/text.png", b"not an image")]);
        let dest = dir.join("c");
        let plan = plan_import(&zip_path, &[], &dest).unwrap();
        assert_eq!(plan.new_items.len(), 4);
        assert_eq!(plan.covers_missing, 4);
        assert!(plan.new_items.iter().all(|(d, _)| d.cover_path.is_none()));
        assert!(!dir.join("evil.png").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn discard_removes_only_stored_covers() {
        let dir = fresh_dir("discard");
        fs::write(dir.join("keep.png"), PNG).unwrap();
        fs::write(dir.join("x.png"), PNG).unwrap();
        let mut data = item(1, "T", None).data;
        data.cover_path = Some("covers/x.png".into());
        let plan = ImportPlan { new_items: vec![(data, None)], duplicates: 0, invalid: 0, covers_missing: 0 };
        plan.discard_covers(&dir);
        assert!(!dir.join("x.png").exists());
        assert!(dir.join("keep.png").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn timestamp_check() {
        assert!(valid_timestamp("2026-12-09T10:00:00Z"));
        assert!(!valid_timestamp("2026-12-09 10:00:00"));
        assert!(!valid_timestamp("yesterday"));
        assert!(!valid_timestamp(""));
    }

    #[test]
    fn full_cycle_through_real_databases() {
        use crate::db::Database;
        let dir = fresh_dir("full-cycle");
        fs::write(dir.join("a.png"), PNG).unwrap();
        let src = Database::open_in_memory().unwrap();
        for (title, cover) in [("Old", Some("a.png")), ("New", None)] {
            let mut d = item(1, title, cover).data;
            d.cover_path = cover.map(String::from);
            src.insert(&d).unwrap();
        }
        let zip_path = dir.join("backup.zip");
        let now = src.now_utc().unwrap();
        export_to(&zip_path, &src.list(None, None).unwrap(), &now, &|p| dir.join(p)).unwrap();

        // Restore into an empty library: same items, same dates, cover file present.
        let dst = Database::open_in_memory().unwrap();
        let covers_dir = dir.join("covers");
        let plan = plan_import(&zip_path, &dst.list(None, None).unwrap(), &covers_dir).unwrap();
        dst.insert_many(&plan.new_items).unwrap();
        let (a, b) = (src.list(None, None).unwrap(), dst.list(None, None).unwrap());
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.added_at, y.added_at);
            assert_eq!(x.data.title, y.data.title);
        }
        let restored = b.iter().find_map(|i| i.data.cover_path.clone()).unwrap();
        assert_eq!(fs::read(covers_dir.join(restored.strip_prefix("covers/").unwrap())).unwrap(), PNG);

        // Importing the same file again changes nothing.
        let again = plan_import(&zip_path, &dst.list(None, None).unwrap(), &covers_dir).unwrap();
        assert_eq!((again.new_items.len(), again.duplicates), (0, 2));
        let _ = fs::remove_dir_all(&dir);
    }
}
