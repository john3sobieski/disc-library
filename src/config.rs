use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const DB_FILE: &str = "disc-library.db";
const COVERS_DIR: &str = "covers";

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

// Stage 4+: API keys.
