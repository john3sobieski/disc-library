//! Cover storage. Images are validated and copied (or downloaded) into the
//! `covers/` folder next to the exe. The database stores the relative path.

use std::fs;
use std::io::Read;
use std::path::{Component, Path};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::config;
use crate::i18n::{tf, tr, Msg};

/// Upper bound for one cover file, local or downloaded.
pub const MAX_BYTES: u64 = 15 * 1024 * 1024;
/// Prefix of paths managed by the app (relative to the data dir).
const CACHE_PREFIX: &str = "covers/";

pub fn is_url(s: &str) -> bool {
    let s = s.trim().to_ascii_lowercase();
    s.starts_with("http://") || s.starts_with("https://")
}

/// True for paths of the form `covers/<name>` that stay inside the cache folder.
pub fn is_cached(path: &str) -> bool {
    path.starts_with(CACHE_PREFIX)
        && Path::new(path).components().all(|c| matches!(c, Component::Normal(_)))
}

/// Detects the image type by its first bytes. The file name is never trusted.
pub fn extension_by_magic(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else {
        None
    }
}

/// Error text for a file that is not a PNG or JPEG. Callers compare errors with it, so it is
/// always built in the current language.
pub fn not_supported() -> String {
    tr(Msg::CoverNotSupported).to_string()
}

/// Writes the image into `dir` under a unique name and returns that file name.
fn store_bytes_in(dir: &Path, bytes: &[u8]) -> Result<String, String> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let ext = extension_by_magic(bytes).ok_or_else(not_supported)?;
    fs::create_dir_all(dir).map_err(|e| tf(Msg::CoverCannotCreateFolder, &[&e]))?;
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let name = format!("cover-{nanos}-{}.{ext}", COUNTER.fetch_add(1, Ordering::Relaxed));
    fs::write(dir.join(&name), bytes).map_err(|e| tf(Msg::CoverCannotSave, &[&e]))?;
    Ok(name)
}

fn store_bytes(bytes: &[u8]) -> Result<String, String> {
    store_in(&config::covers_dir(), bytes)
}

/// Like `store_bytes`, but into any folder. Returns the `covers/<name>` path for the database.
pub fn store_in(dir: &Path, bytes: &[u8]) -> Result<String, String> {
    store_bytes_in(dir, bytes).map(|name| format!("{CACHE_PREFIX}{name}"))
}

/// Copies a local image into the cache. Returns the path to store in the database.
pub fn import_file(src: &Path) -> Result<String, String> {
    let file = fs::File::open(src).map_err(|e| tf(Msg::CoverCannotRead, &[&e]))?;
    let mut buf = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| tf(Msg::CoverCannotRead, &[&e]))?;
    if buf.len() as u64 > MAX_BYTES {
        return Err(tr(Msg::CoverFileTooLarge).into());
    }
    store_bytes(&buf)
}

/// Error text for an HTTP 404 on a cover URL (the Cover Art Archive has no art for many releases).
pub fn not_found() -> String {
    tr(Msg::CoverNotFound).to_string()
}

/// Downloads an image into the cache. Blocking: call it from a background thread.
pub fn download(url: &str) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .user_agent("disc-library/0.1")
        .build();
    let resp = agent.get(url.trim()).call().map_err(|e| match e {
        ureq::Error::Status(404, _) => not_found(),
        other => tf(Msg::DownloadFailed, &[&other]),
    })?;
    let mut buf = Vec::new();
    resp.into_reader()
        .take(MAX_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| tf(Msg::DownloadFailed, &[&e]))?;
    if buf.len() as u64 > MAX_BYTES {
        return Err(tr(Msg::ImageTooLarge).into());
    }
    store_bytes(&buf)
}

/// Deletes a cached cover. Paths outside the cache folder (user's own files) are never touched.
pub fn remove_cached(path: &str) {
    if is_cached(path) {
        let _ = fs::remove_file(config::data_dir().join(path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
    const JPG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 0];

    #[test]
    fn detects_urls() {
        assert!(is_url("https://example.com/a.jpg"));
        assert!(is_url("  HTTP://example.com/a.jpg"));
        assert!(!is_url("C:\\covers\\a.jpg"));
        assert!(!is_url("ftp://example.com/a.jpg"));
    }

    #[test]
    fn cache_paths_stay_inside_folder() {
        assert!(is_cached("covers/cover-1-0.jpg"));
        assert!(!is_cached("covers/../secret.db"));
        assert!(!is_cached("/covers/a.jpg"));
        assert!(!is_cached("other/a.jpg"));
        assert!(!is_cached("C:\\covers\\a.jpg"));
    }

    #[test]
    fn detects_image_types_by_content() {
        assert_eq!(extension_by_magic(PNG), Some("png"));
        assert_eq!(extension_by_magic(JPG), Some("jpg"));
        assert_eq!(extension_by_magic(b"GIF89a"), None);
        assert_eq!(extension_by_magic(b""), None);
    }

    #[test]
    fn stores_with_unique_names() {
        let dir = std::env::temp_dir().join("disc-library-test-covers");
        let a = store_bytes_in(&dir, PNG).unwrap();
        let b = store_bytes_in(&dir, PNG).unwrap();
        assert_ne!(a, b);
        assert!(a.ends_with(".png"));
        assert!(dir.join(&a).is_file());
        assert!(store_bytes_in(&dir, b"not an image").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
