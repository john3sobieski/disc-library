use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const DB_FILE: &str = "stacklog.db";
/// Name used before the app was renamed. Such a file is renamed to `DB_FILE` on start.
const LEGACY_DB_FILE: &str = "disc-library.db";
const COVERS_DIR: &str = "covers";
const SETTINGS_FILE: &str = "settings.json";
const TMDB_KEY_FIELD: &str = "tmdb_api_key";
const INSTALL_FILE: &str = "install.ini";

/// Folder of the running executable. Falls back to the working directory if unknown.
fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Values the Windows installer writes to `install.ini` next to the exe.
#[derive(Debug, Default, PartialEq)]
struct InstallConfig {
    data_dir: Option<PathBuf>,
    currency: Option<String>,
    /// Language code picked in the installer (`en`, `ru`, `es`, `de`, `fr`).
    language: Option<String>,
}

/// Parses `key=value` lines (`#` and `;` start comments). Unknown keys are ignored, a BOM is skipped.
fn parse_install(text: &str) -> InstallConfig {
    let mut cfg = InstallConfig::default();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            // A relative path would depend on the working directory, so only absolute ones count.
            "data_dir" if Path::new(value).is_absolute() => cfg.data_dir = Some(PathBuf::from(value)),
            "currency" if !value.is_empty() => cfg.currency = Some(value.to_ascii_uppercase()),
            "language" if !value.is_empty() => cfg.language = Some(value.to_ascii_lowercase()),
            _ => {}
        }
    }
    cfg
}

fn install_config() -> &'static InstallConfig {
    static CFG: OnceLock<InstallConfig> = OnceLock::new();
    CFG.get_or_init(|| {
        fs::read_to_string(exe_dir().join(INSTALL_FILE)).map(|t| parse_install(&t)).unwrap_or_default()
    })
}

/// Currency chosen in the installer (uppercase), if any. The caller checks it against its own list.
pub fn installer_currency() -> Option<String> {
    install_config().currency.clone()
}

/// Language chosen in the installer (lowercase code), if any. The caller checks it against its own list.
pub fn installer_language() -> Option<String> {
    install_config().language.clone()
}

/// Where the library, covers and settings live: the folder chosen in the installer,
/// or next to the exe (portable) when there is no `install.ini`.
pub fn data_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| match install_config().data_dir.clone() {
        Some(dir) => {
            let _ = fs::create_dir_all(&dir);
            dir
        }
        None => exe_dir(),
    })
}

pub fn db_path() -> PathBuf {
    resolve_db(&data_dir())
}

/// `stacklog.db` in `dir`. A library left under the old name is renamed first, so no data is lost;
/// if the rename fails, the old file keeps being used.
fn resolve_db(dir: &Path) -> PathBuf {
    let new = dir.join(DB_FILE);
    let old = dir.join(LEGACY_DB_FILE);
    if !new.exists() && old.exists() && fs::rename(&old, &new).is_err() {
        return old;
    }
    new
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

/// The user's own TMDB key, stored in `settings.json` in the data folder. Never commit that file.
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
    write_values(path, &[(TMDB_KEY_FIELD, key.trim())])
}

/// Sets several string values in `settings.json`, keeping everything else in the file.
fn write_values(path: &Path, values: &[(&str, &str)]) -> Result<(), String> {
    let mut settings = read_settings(path);
    for (k, v) in values {
        settings.insert((*k).into(), serde_json::Value::String((*v).to_string()));
    }
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| crate::i18n::tf(crate::i18n::Msg::CannotSaveSettings, &[&e]))
}

/// A string setting from `settings.json` (view options and the like).
pub fn setting(name: &str) -> Option<String> {
    read_settings(&data_dir().join(SETTINGS_FILE)).get(name)?.as_str().map(str::to_string)
}

pub fn save_settings(values: &[(&str, &str)]) -> Result<(), String> {
    write_values(&data_dir().join(SETTINGS_FILE), values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_round_trip_keeps_other_settings() {
        let dir = std::env::temp_dir().join("stacklog-test-settings");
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

    #[test]
    fn values_are_written_without_touching_the_key() {
        let dir = std::env::temp_dir().join("stacklog-test-settings-values");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        write_key(&path, "abc123").unwrap();
        write_values(&path, &[("ui_tab", "book"), ("ui_view", "grid")]).unwrap();
        write_values(&path, &[("ui_tab", "music")]).unwrap();
        let map = read_settings(&path);
        assert_eq!(map.get("ui_tab").and_then(|v| v.as_str()), Some("music"));
        assert_eq!(map.get("ui_view").and_then(|v| v.as_str()), Some("grid"));
        assert_eq!(read_key(&path).as_deref(), Some("abc123"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_file_is_parsed() {
        let dir = std::env::temp_dir().join("Мои данные");
        let text = format!("\u{feff}# comment\r\nData_Dir = {}\r\ncurrency=usd\r\nlanguage=ru\r\n", dir.display());
        let cfg = parse_install(&text);
        assert_eq!(cfg.data_dir, Some(dir));
        assert_eq!(cfg.currency.as_deref(), Some("USD"));
        assert_eq!(cfg.language.as_deref(), Some("ru"));
    }

    #[test]
    fn install_file_ignores_relative_paths_and_junk() {
        assert_eq!(parse_install("data_dir=relative\\folder\ncurrency=\nno equals sign\n"), InstallConfig::default());
        assert_eq!(parse_install(""), InstallConfig::default());
    }

    #[test]
    fn old_database_name_is_migrated() {
        let dir = std::env::temp_dir().join("stacklog-test-legacy-db");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // Nothing there yet: the new name is used.
        assert_eq!(resolve_db(&dir), dir.join("stacklog.db"));
        // A library under the old name is renamed and its content kept.
        fs::write(dir.join("disc-library.db"), b"old data").unwrap();
        assert_eq!(resolve_db(&dir), dir.join("stacklog.db"));
        assert!(!dir.join("disc-library.db").exists());
        assert_eq!(fs::read(dir.join("stacklog.db")).unwrap(), b"old data");
        // Both exist: the new one wins and the old one is left alone.
        fs::write(dir.join("disc-library.db"), b"other").unwrap();
        assert_eq!(resolve_db(&dir), dir.join("stacklog.db"));
        assert_eq!(fs::read(dir.join("stacklog.db")).unwrap(), b"old data");
        let _ = fs::remove_dir_all(&dir);
    }
}
