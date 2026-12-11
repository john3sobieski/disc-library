<p align="center"><img src="assets/logo.svg" width="112" alt="Stacklog logo"></p>

<h1 align="center">Stacklog</h1>

[English](README.md) | [Русский](README.ru.md) | [Español](README.es.md) | [Deutsch](README.de.md) | Français

Catalogue de bureau d'une collection personnelle de supports physiques : CD (musique), DVD/Blu-ray (films) et livres.
Suit ce que vous possédez et une liste de souhaits, avec les prix, les liens vers les boutiques et les jaquettes.

Statut : développement précoce.

Les éléments peuvent être remplis en ligne : la musique depuis MusicBrainz (par code-barres ou titre) avec la jaquette du Cover Art Archive, les films et séries depuis TMDB (il faut votre propre clé API gratuite), les livres depuis Open Library (par ISBN ou titre, sans clé). La saisie manuelle fonctionne toujours.

La liste peut être filtrée par recherche et triée, et le bouton « Dépenses » montre combien d'argent a été dépensé par catégorie (par devise, sans conversion).

Raccourcis : Ctrl+N ajoute un élément, Ctrl+F place le curseur dans la recherche, Échap ferme une fenêtre. La liste peut être aérée ou compacte, et vos options d'affichage sont mémorisées.

Le menu « Sauvegarde » exporte toute la bibliothèque (avec les jaquettes) dans un seul fichier ZIP et la réimporte. L'importation ajoute seulement des éléments et ignore ceux qui sont déjà dans la bibliothèque.

L'interface existe en anglais, russe, espagnol, allemand et français. Choisissez la langue dans la liste déroulante en haut à droite ; le choix est mémorisé. Au premier démarrage, l'application utilise la langue choisie dans l'installateur ou, à défaut (par exemple avec l'exe portable), l'anglais. Les textes se trouvent dans `src/i18n.rs`. La mention de TMDB ci-dessous reste volontairement en anglais.

Réalisé avec Rust et egui. Les données sont stockées en local dans SQLite, par défaut à côté de l'exécutable (portable). Un installateur peut indiquer à l'application un autre dossier de données, la devise par défaut et la langue via un fichier `install.ini` placé à côté de l'exécutable.

## Compilation

    cargo run --release

Les `.exe` Windows sont produits par GitHub Actions. Chaque build réussi de `main` est publié sur la page Releases sous le nom « Stacklog v<version> » avec deux fichiers : l'installateur (`...-setup.exe`) et l'exe portable. La version est lue dans `Cargo.toml` (x.y.z, avec un suffixe facultatif comme `-1`). Augmentez `version` à cet endroit pour obtenir une nouvelle release ; repousser la même version remplace l'exe de cette release.

## Installateur

`installer/stacklog.iss` est un script Inno Setup 6. Il installe uniquement pour l'utilisateur courant (sans droits d'administrateur) et demande la langue (anglais, russe, espagnol, allemand ou français), le dossier de données et la devise par défaut, qu'il écrit dans `install.ini`. La désinstallation ne supprime jamais le dossier de données.

    cargo build --release
    iscc /DAppVersion=0.1.9 /DAppNumVersion=0.1.9 installer\stacklog.iss

Le fichier d'installation est créé dans `dist\`.

## Licence

[PolyForm Noncommercial License 1.0.0](LICENSE). Gratuite pour un usage personnel et tout autre usage non commercial ; un usage commercial demande une autorisation distincte de l'auteur. C'est une licence à code source disponible (source-available), pas une licence open source.

## Crédits

This product uses TMDB and the TMDB APIs but is not endorsed, certified, or otherwise approved by TMDB.

Les données et les couvertures des livres proviennent d'[Open Library](https://openlibrary.org).
