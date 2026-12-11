<p align="center"><img src="assets/logo.svg" width="112" alt="Stacklog-Logo"></p>

<h1 align="center">Stacklog</h1>

<p align="center">Ein schneller Katalog für deine physische Sammlung, der auch offline funktioniert: CDs, DVD / Blu-ray und Bücher.</p>

<p align="center"><a href="README.md">English</a> | <a href="README.ru.md">Русский</a> | <a href="README.es.md">Español</a> | Deutsch | <a href="README.fr.md">Français</a></p>

<p align="center"><a href="../../releases/latest"><b>Neueste Version herunterladen</b></a></p>

---

Stacklog behält im Blick, was schon im Regal steht und was du noch kaufen willst, mit Preisen, Shop-Links und großen Covern. Alles bleibt auf deinem Computer: kein Konto, keine Cloud, keine Werbung.

<p align="center"><img src="assets/screenshots/list.png" alt="Bücherliste mit großen Covern, Preisen und Status"></p>
<p align="center"><img src="assets/screenshots/grid-spent.png" width="49%" alt="Rasteransicht mit dem Fenster „Ausgaben“"> <img src="assets/screenshots/edit.png" width="49%" alt="Bearbeitungsformular mit Suche in Open Library"></p>

## Funktionen

**Sammlung**
- Drei Bereiche mit demselben Ablauf: **CD** (Musik), **DVD / Blu-ray / 4K UHD** (Filme und Serien) und **Bücher** (gebundene Ausgabe, Taschenbuch).
- Jeder Eintrag ist entweder **Im Besitz** oder auf der **Wunschliste**, mit Preis, Währung, Shop-Link, Barcode oder ISBN, Jahr, Label / Studio / Verlag und Notizen.
- Cover aus einer Datei oder einer URL (PNG, JPEG), lokal gespeichert und damit auch offline sichtbar.

**Automatische Suche**
- Musik aus **MusicBrainz** per Barcode oder Titel, das Cover aus dem **Cover Art Archive**.
- Filme und Serien aus **TMDB** per Titel (dafür brauchst du deinen eigenen kostenlosen API-Schlüssel).
- Bücher aus **Open Library** per ISBN oder Titel und Autor (ohne Schlüssel).
- Die passende Ausgabe wählst du mit einem Klick aus den Ergebnissen. Die manuelle Eingabe funktioniert immer.

**Ansicht**
- **Liste** mit großen Covern oder **Raster** aus Covern, **geräumig** oder **kompakt**.
- Suche in Titel, Interpret / Regie / Autor, Label, Barcode / ISBN und Notizen.
- Sortierung nach Hinzufügedatum, Titel, Preis oder Jahr. Filter: Alle / Im Besitz / Wunschliste.

**Geld**
- Das Fenster **„Ausgaben“** zeigt, wie viel in jeden Bereich und in die ganze Sammlung geflossen ist, dazu den Gesamtwert der Wunschliste.
- Mehrere Währungen nebeneinander, nie vermischt oder umgerechnet. Einträge ohne Preis werden gesondert gezählt, damit die Summen nicht genauer wirken, als sie sind.

**Sicherung**
- Die ganze Bibliothek samt Covern in eine ZIP-Datei exportieren und auf jedem Computer wieder importieren.
- Der Import fügt nur Einträge hinzu und überspringt vorhandene, ein zweiter Durchlauf schadet also nicht.

**Optik**
- Tiefschwarzes OLED-Design mit ruhigen Akzentfarben je Bereich.
- Fünf Sprachen: English, Русский, Español, Deutsch, Français.
- Merkt sich Tab, Filter, Ansicht, Dichte, Sortierung und Sprache.

## Installation

Auf der Seite [Releases](../../releases/latest) gibt es zwei Dateien für Windows (x64):

| Datei | Was es ist |
|---|---|
| `stacklog-v<Version>-windows-x64-setup.exe` | Installer. Keine Administratorrechte nötig. Fragt nach Sprache, Datenordner (Standard: `Dokumente\Stacklog`) und Standardwährung. Beim Deinstallieren bleiben deine Daten erhalten. |
| `stacklog-v<Version>-windows-x64.exe` | Portable Version. In einen beliebigen Ordner legen: Die Bibliothek wird direkt daneben gespeichert. |

Die Dateien sind nicht signiert, daher kann Windows SmartScreen beim ersten Start vor einem unbekannten Herausgeber warnen.

### TMDB-Schlüssel (nur für Filme)

Die Filmsuche nutzt TMDB, das einen persönlichen API-Schlüssel verlangt. Lege ein kostenloses Konto auf [themoviedb.org](https://www.themoviedb.org) an, beantrage in den Kontoeinstellungen einen API-Schlüssel und füge ihn in Stacklog ein: Öffne das Formular zum Hinzufügen im Tab DVD / BLU-RAY und klicke auf **API-Schlüssel**. Der Schlüssel liegt nur in deinem Datenordner (`settings.json`) und verlässt den Computer nur in Anfragen an TMDB.

## Tastenkürzel

| Tasten | Aktion |
|---|---|
| Strg+N | Eintrag hinzufügen |
| Strg+F | Zur Suche springen |
| Esc oder Klick außerhalb des Fensters | Offenes Fenster schließen (ohne Speichern) |

## Deine Daten

Im Datenordner liegen die Bibliothek (`stacklog.db`, SQLite), der Ordner `covers` und `settings.json`. Bei der portablen Version ist das der Ordner der exe, bei der installierten der im Installer gewählte Ordner. Für den Umzug auf einen anderen Computer nutze **Sicherung → Exportieren** und **Importieren** oder kopiere einfach den Datenordner.

## Aus dem Quellcode bauen

    cargo run --release

Die Windows-Builds kommen aus GitHub Actions: Jeder erfolgreiche Build von `main` wird als Release „Stacklog v<Version>“ veröffentlicht, die Version stammt aus `Cargo.toml` (`x.y.z`, optional mit Suffix wie `-1`). Ein erneuter Push derselben Version ersetzt die Dateien dieses Releases.

Der Installer ist ein Inno-Setup-6-Skript:

    cargo build --release
    iscc /DAppVersion=0.1.9 /DAppNumVersion=0.1.9 installer\stacklog.iss

Die Setup-Datei landet in `dist\`. Die Texte der Oberfläche stehen in `src/i18n.rs`.

Gebaut mit Rust, [egui](https://github.com/emilk/egui) und SQLite.

## Lizenz

[PolyForm Noncommercial License 1.0.0](LICENSE.md). Kostenlos für private und andere nichtkommerzielle Nutzung; für kommerzielle Nutzung ist eine gesonderte Erlaubnis des Autors nötig. Das ist eine Source-available-Lizenz, keine Open-Source-Lizenz.

## Danksagung

This product uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB.

Musikdaten von [MusicBrainz](https://musicbrainz.org), Cover aus dem [Cover Art Archive](https://coverartarchive.org). Buchdaten und Cover stammen von [Open Library](https://openlibrary.org).
