<p align="center"><img src="assets/logo.svg" width="112" alt="Stacklog logo"></p>

<h1 align="center">Stacklog</h1>

[English](README.md) | [Русский](README.ru.md) | [Español](README.es.md) | Deutsch | [Français](README.fr.md)

Desktop-Katalog für eine persönliche Sammlung physischer Medien: CDs (Musik), DVD/Blu-ray (Filme) und Bücher.
Verwaltet, was du besitzt, und eine Wunschliste, mit Preisen, Shop-Links und Covern.

Status: frühe Entwicklung.

Einträge lassen sich online ausfüllen: Musik über MusicBrainz (per Barcode oder Titel) mit dem Cover aus dem Cover Art Archive, Filme und Serien über TMDB (dafür brauchst du deinen eigenen kostenlosen API-Schlüssel), Bücher über Open Library (per ISBN oder Titel, ohne Schlüssel). Die manuelle Eingabe funktioniert immer.

Die Liste lässt sich durchsuchen und sortieren, und die Schaltfläche „Ausgaben“ zeigt, wie viel Geld pro Kategorie ausgegeben wurde (je Währung, ohne Umrechnung).

Tastenkürzel: Strg+N fügt einen Eintrag hinzu, Strg+F springt zur Suche, Esc schließt ein Fenster. Die Liste kann geräumig oder kompakt sein, deine Ansichtsoptionen werden gespeichert.

Das Menü „Sicherung“ exportiert die gesamte Bibliothek (mit Covern) in eine ZIP-Datei und importiert sie wieder. Der Import fügt nur Einträge hinzu und überspringt solche, die schon in der Bibliothek sind.

Die Oberfläche gibt es auf Englisch, Russisch, Spanisch, Deutsch und Französisch. Die Sprache wählst du im Dropdown oben rechts, die Wahl wird gespeichert. Beim ersten Start nutzt die App die im Installer gewählte Sprache, sonst (zum Beispiel bei der portablen exe) Englisch. Die Texte stehen in `src/i18n.rs`. Der TMDB-Hinweis weiter unten bleibt absichtlich auf Englisch.

Gebaut mit Rust und egui. Die Daten liegen lokal in SQLite, standardmäßig neben der ausführbaren Datei (portabel). Ein Installer kann der App über eine `install.ini` neben der ausführbaren Datei einen anderen Datenordner, die Standardwährung und die Sprache mitgeben.

## Build

    cargo run --release

Die Windows-`.exe` baut GitHub Actions. Jeder erfolgreiche Build von `main` wird auf der Releases-Seite als „Stacklog v<Version>“ mit zwei Dateien veröffentlicht: dem Setup (`...-setup.exe`) und der portablen exe. Die Version stammt aus `Cargo.toml` (x.y.z, optional mit Suffix wie `-1`). Erhöhe dort `version`, um ein neues Release zu bekommen; ein erneuter Push derselben Version ersetzt die exe in diesem Release.

## Installer

`installer/stacklog.iss` ist ein Inno-Setup-6-Skript. Es installiert nur für den aktuellen Benutzer (ohne Administratorrechte) und fragt nach der Sprache (Englisch, Russisch, Spanisch, Deutsch oder Französisch), dem Datenordner und der Standardwährung, die es in `install.ini` schreibt. Beim Deinstallieren wird der Datenordner nie gelöscht.

    cargo build --release
    iscc /DAppVersion=0.1.9 /DAppNumVersion=0.1.9 installer\stacklog.iss

Die Setup-Datei landet in `dist\`.

## Lizenz

[PolyForm Noncommercial License 1.0.0](LICENSE). Kostenlos für private und andere nichtkommerzielle Nutzung; für kommerzielle Nutzung ist eine gesonderte Erlaubnis des Autors nötig. Das ist eine Source-available-Lizenz, keine Open-Source-Lizenz.

## Danksagung

This product uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB.

Buchdaten und Cover stammen von [Open Library](https://openlibrary.org).
