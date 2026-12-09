use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const DB_FILE: &str = "disc-library.db";
const COVERS_DIR: &str = "covers";
const SETTINGS_FILE: &str = "settings.json";
const TMDB_KEY_FIELD: &str = "tmdb_api_key";

/// Portable storage: all app data lives next to the executable.
/// Falls back to the working directory if the exe path is unknown.
pub fn data_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."))
    })
}

pub fn db_path() -> PathBuf {
    data_dir().join(DB_FILE)
}

pub fn covers_dir() -> PathBuf {
    data_dir().join(COVERS_DIR)
}

/// Turns a stored cover path into a real path: relative ones live in the data dir.
pub fn resolve_cover(stored: &str) -> PathBuf {
    let p = Path::new(stored);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        data_dir().join(p)
    }
}

/// The user's own TMDB key, stored in `settings.json` next to the exe. Never commit that file.
pub fn tmdb_key() -> Option<String> {
    read_key(&data_dir().join(SETTINGS_FILE))
}

pub fn save_tmdb_key(key: &str) -> Result<(), String> {
    write_key(&data_dir().join(SETTINGS_FILE), key)
}

fn read_settings(path: &Path) -> serde_json::Map<String, serde_json::Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn read_key(path: &Path) -> Option<String> {
    let key = read_settings(path).get(TMDB_KEY_FIELD)?.as_str()?.trim().to_string();
    (!key.is_empty()).then_some(key)
}

fn write_key(path: &Path, key: &str) -> Result<(), String> {
    let mut settings = read_settings(path);
    settings.insert(TMDB_KEY_FIELD.into(), serde_json::Value::String(key.trim().to_string()));
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| format!("Cannot save settings: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_round_trip_keeps_other_settings() {
        let dir = std::env::temp_dir().join("disc-library-test-settings");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        assert_eq!(read_key(&path), None);
        fs::write(&path, r#"{"other": 1}"#).unwrap();
        write_key(&path, "  abc123 ").unwrap();
        assert_eq!(read_key(&path).as_deref(), Some("abc123"));
        assert!(fs::read_to_string(&path).unwrap().contains("\"other\""));
        let _ = fs::remove_dir_all(&dir);
    }
}
