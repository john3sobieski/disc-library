use std::path::PathBuf;

const DB_FILE: &str = "disc-library.db";

/// Portable storage: the database lives next to the executable.
/// Falls back to the working directory if the exe path is unknown.
pub fn db_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(DB_FILE)))
        .unwrap_or_else(|| PathBuf::from(DB_FILE))
}

// Stage 4+: API keys.
