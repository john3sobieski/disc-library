# Disc Library

Desktop catalog of a personal collection of physical media: CDs (music) and DVD/Blu-ray (movies).
Tracks owned items and a wishlist, with prices, store links and cover art.

Status: early development.

Music items can be filled in from MusicBrainz (by barcode or title) with the cover from the Cover Art Archive; manual entry always works.

Built with Rust and egui. Data is stored locally in SQLite.

## Build

    cargo run --release

Windows `.exe` builds are produced by GitHub Actions (Actions tab, build artifacts).
