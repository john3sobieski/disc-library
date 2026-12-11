<p align="center"><img src="assets/logo.svg" width="112" alt="Stacklog logo"></p>

<h1 align="center">Stacklog</h1>

<p align="center">A fast, offline-first catalog for your physical collection: CDs, DVD / Blu-ray and books.</p>

<p align="center">English | <a href="README.ru.md">Русский</a> | <a href="README.es.md">Español</a> | <a href="README.de.md">Deutsch</a> | <a href="README.fr.md">Français</a></p>

<p align="center"><a href="../../releases/latest"><b>Download the latest release</b></a></p>

---

Stacklog keeps track of what is already on your shelf and what you still want to buy, with prices, store links and big cover art. Everything stays on your computer: no account, no cloud, no ads.

<p align="center"><img src="assets/screenshots/list.png" alt="Book list with large covers, prices and status"></p>
<p align="center"><img src="assets/screenshots/grid-spent.png" width="49%" alt="Grid view with the Money spent window"> <img src="assets/screenshots/edit.png" width="49%" alt="Edit form with Open Library lookup"></p>

## Features

**Collection**
- Three sections with the same workflow: **CD** (music), **DVD / Blu-ray / 4K UHD** (movies and series) and **books** (hardcover, paperback).
- Every item is either **Owned** or on the **Wishlist**, with price, currency, store link, barcode or ISBN, year, label / studio / publisher and notes.
- Covers from a local file or a URL (PNG, JPEG), saved locally so they work offline.

**Automatic lookup**
- Music from **MusicBrainz** by barcode or title, with the cover from the **Cover Art Archive**.
- Movies and series from **TMDB** by title (needs your own free API key).
- Books from **Open Library** by ISBN or title and author (no key needed).
- Pick the right edition from the results with one click. Manual entry always works too.

**Browsing**
- **List** with large covers or a **Grid** of covers, in a **Roomy** or **Compact** layout.
- Search across title, artist / director / author, label, barcode / ISBN and notes.
- Sort by date added, title, price or year. Filter by All / Owned / Wishlist.

**Money**
- The **Spent** window shows how much went into each section and into the whole collection, plus the total cost of the wishlist.
- Several currencies side by side, never mixed or converted. Items without a price are counted separately, so totals never look more precise than they are.

**Backup**
- Export the whole library with covers into one ZIP file and import it back on any computer.
- Import only adds items and skips ones you already have, so it is safe to run twice.

**Look and feel**
- Pure black OLED theme with calm accent colors per section.
- Five interface languages: English, Русский, Español, Deutsch, Français.
- Remembers your tab, filter, view, layout, sorting and language.

## Install

On the [Releases](../../releases/latest) page there are two Windows (x64) files:

| File | What it is |
|---|---|
| `stacklog-v<version>-windows-x64-setup.exe` | Installer. No admin rights needed. Asks for the language, the data folder (default: `Documents\Stacklog`) and the default currency. Uninstalling never deletes your data. |
| `stacklog-v<version>-windows-x64.exe` | Portable version. Put it in any folder: the library is stored right next to it. |

The files are not code-signed, so Windows SmartScreen may warn about an unknown publisher on the first start.

### TMDB key (movies only)

Movie lookup uses TMDB, which requires a personal API key. Create a free account at [themoviedb.org](https://www.themoviedb.org), request an API key in your account settings and paste it into Stacklog: open the add form on the DVD / BLU-RAY tab and press **API key**. The key is stored only in your data folder (`settings.json`) and never leaves your computer except in requests to TMDB.

## Shortcuts

| Keys | Action |
|---|---|
| Ctrl+N | Add an item |
| Ctrl+F | Jump to search |
| Esc or a click outside the window | Close the open window (without saving) |

## Your data

The data folder holds the library (`stacklog.db`, SQLite), the `covers` folder and `settings.json`. For the portable version it is the folder of the exe; for the installed version it is the folder chosen in the installer. To move to another computer, use **Backup → Export** and **Import**, or just copy the data folder.

## Building from source

    cargo run --release

Windows builds come from GitHub Actions: every successful build of `main` is published as a release named "Stacklog v<version>", with the version from `Cargo.toml` (`x.y.z`, optionally with a suffix like `-1`). Pushing the same version again replaces the files of that release.

The installer is an Inno Setup 6 script:

    cargo build --release
    iscc /DAppVersion=0.1.9 /DAppNumVersion=0.1.9 installer\stacklog.iss

The setup file is written to `dist\`. Interface texts live in `src/i18n.rs`.

Built with Rust, [egui](https://github.com/emilk/egui) and SQLite.

## License

[PolyForm Noncommercial License 1.0.0](LICENSE.md). Free for personal and other noncommercial use; commercial use needs separate permission from the author. This is a source-available license, not an open-source one.

## Credits

This product uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB.

Music data from [MusicBrainz](https://musicbrainz.org), covers from the [Cover Art Archive](https://coverartarchive.org). Book data and covers come from [Open Library](https://openlibrary.org).
