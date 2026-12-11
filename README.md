<p align="center"><img src="assets/logo.svg" width="112" alt="Stacklog logo"></p>

<h1 align="center">Stacklog</h1>

English | [Русский](README.ru.md) | [Español](README.es.md) | [Deutsch](README.de.md) | [Français](README.fr.md)

Desktop catalog of a personal collection of physical media: CDs (music), DVD/Blu-ray (movies) and books.
Tracks owned items and a wishlist, with prices, store links and cover art.

Status: early development.

Items can be filled in online: music from MusicBrainz (by barcode or title) with the cover from the Cover Art Archive, movies and series from TMDB (needs your own free API key), books from Open Library (by ISBN or title, no key needed). Manual entry always works.

The list can be searched and sorted, and the Spent button shows how much money has been spent per category (per currency, no conversion).

Shortcuts: Ctrl+N adds an item, Ctrl+F jumps to search, Esc closes a window. The list can be roomy or compact, and your view options are remembered.

The Backup menu exports the whole library (with covers) to one ZIP file and imports it back. Import only adds items and skips ones that are already in the library.

The interface comes in English, Russian, Spanish, German and French. Pick the language in the drop-down at the top right; the choice is remembered. On the first start the app uses the language chosen in the installer, or English if there is none (for example, the portable exe). The texts are in `src/i18n.rs`. The TMDB credit below stays in English on purpose.

Built with Rust and egui. Data is stored locally in SQLite, by default next to the executable (portable). An installer can point the app to another data folder and set the default currency and the language through an `install.ini` file placed next to the executable.

## Build

    cargo run --release

Windows `.exe` builds are produced by GitHub Actions. Every successful build of `main` is published on the Releases page as "Stacklog v<version>" with two files: the setup (`...-setup.exe`) and the portable exe. The version is taken from `Cargo.toml` (x.y.z, optionally with a suffix like `-1`). Bump `version` there to get a new release; pushing the same version again replaces the exe in that release.

## Installer

`installer/stacklog.iss` is an Inno Setup 6 script. It installs for the current user only (no admin rights) and asks for the language (English, Russian, Spanish, German or French), the data folder and the default currency, which it writes to `install.ini`. Uninstalling never deletes the data folder.

    cargo build --release
    iscc /DAppVersion=0.1.9 /DAppNumVersion=0.1.9 installer\stacklog.iss

The setup file is written to `dist\`.

## License

[PolyForm Noncommercial License 1.0.0](LICENSE). Free for personal and other noncommercial use; commercial use needs separate permission from the author. This is a source-available license, not an open-source one.

## Credits

This product uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB.

Book data and covers come from [Open Library](https://openlibrary.org).
