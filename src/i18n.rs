//! Interface texts in five languages (English, Russian, Spanish, German, French).
//! Every message is listed once with all five texts, so a missing translation does not compile.
//! `{0}`, `{1}` are placeholders. A text with `|` has plural forms: two (one|many) for most
//! languages, three (one|few|many) for Russian.

use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::models::Format;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En = 0,
    Ru = 1,
    Es = 2,
    De = 3,
    Fr = 4,
}

impl Lang {
    pub const ALL: [Lang; 5] = [Lang::En, Lang::Ru, Lang::Es, Lang::De, Lang::Fr];

    /// Same codes as the language names in the installer script.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
            Lang::Es => "es",
            Lang::De => "de",
            Lang::Fr => "fr",
        }
    }

    /// The language's own name, shown in the language picker.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ru => "Русский",
            Lang::Es => "Español",
            Lang::De => "Deutsch",
            Lang::Fr => "Français",
        }
    }

    /// Accepts `ru`, `RU`, `ru-RU` and `ru_RU`.
    pub fn from_code(code: &str) -> Option<Lang> {
        let short = code.trim().split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
        Lang::ALL.into_iter().find(|l| l.code() == short)
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    Lang::ALL[(CURRENT.load(Ordering::Relaxed) as usize).min(Lang::ALL.len() - 1)]
}

macro_rules! messages {
    ($($key:ident => [$en:expr, $ru:expr, $es:expr, $de:expr, $fr:expr]),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Msg { $($key),* }

        impl Msg {
            #[cfg(test)]
            pub const ALL: &'static [Msg] = &[$(Msg::$key),*];

            fn row(self) -> [&'static str; 5] {
                match self { $(Msg::$key => [$en, $ru, $es, $de, $fr]),* }
            }
        }
    };
}

/// Text of a message in the given language (plural forms still joined by `|`).
fn text(lang: Lang, msg: Msg) -> &'static str {
    msg.row()[lang as usize]
}

/// Fills `{0}`, `{1}`... in one pass, so an argument that contains `{1}` is left alone.
fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' {
            let mut digits = String::new();
            let mut probe = chars.clone();
            while let Some(&d) = probe.peek() {
                if d.is_ascii_digit() {
                    digits.push(d);
                    probe.next();
                } else {
                    break;
                }
            }
            if !digits.is_empty() && probe.peek() == Some(&'}') {
                if let Some(arg) = digits.parse::<usize>().ok().and_then(|i| args.get(i)) {
                    out.push_str(&arg.to_string());
                    probe.next();
                    chars = probe;
                    continue;
                }
            }
        }
        out.push(c);
    }
    out
}

/// Index of the plural form for `n`.
fn plural_index(lang: Lang, n: u64) -> usize {
    match lang {
        Lang::Ru => {
            let (m10, m100) = (n % 10, n % 100);
            if m10 == 1 && m100 != 11 {
                0
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                1
            } else {
                2
            }
        }
        // French counts 0 and 1 as singular.
        Lang::Fr => usize::from(n > 1),
        _ => usize::from(n != 1),
    }
}

fn plural_text(lang: Lang, msg: Msg, n: u64, args: &[&dyn Display]) -> String {
    let forms: Vec<&str> = text(lang, msg).split('|').collect();
    let form = forms.get(plural_index(lang, n)).or(forms.last()).copied().unwrap_or("");
    fill(form, args)
}

/// A message of the current language.
pub fn tr(msg: Msg) -> &'static str {
    text(current(), msg)
}

/// A message with `{0}`, `{1}`... replaced by the arguments.
pub fn tf(msg: Msg, args: &[&dyn Display]) -> String {
    fill(tr(msg), args)
}

/// A message with plural forms; `n` picks the form, the arguments fill the placeholders.
pub fn tp(msg: Msg, n: usize, args: &[&dyn Display]) -> String {
    plural_text(current(), msg, n as u64, args)
}

/// How a format is shown. Stored values stay English (`Hardcover`), only the display changes.
pub fn format_label(format: &Format) -> String {
    match format {
        Format::Hardcover => tr(Msg::FormatHardcover).to_string(),
        Format::Paperback => tr(Msg::FormatPaperback).to_string(),
        other => other.as_str().to_string(),
    }
}

messages! {
    // Tabs
    TabMusic => ["CD", "CD", "CD", "CD", "CD"],
    TabMovies => ["DVD / BLU-RAY", "DVD / BLU-RAY", "DVD / BLU-RAY", "DVD / BLU-RAY", "DVD / BLU-RAY"],
    TabBooks => ["BOOKS", "КНИГИ", "LIBROS", "BÜCHER", "LIVRES"],

    // Status and filters
    All => ["All", "Все", "Todos", "Alle", "Tous"],
    Owned => ["Owned", "Есть", "Tengo", "Im Besitz", "Possédé"],
    Wishlist => ["Wishlist", "Хочу", "Deseados", "Wunschliste", "Souhaité"],
    ItemsCount => [
        "{0} item|{0} items",
        "{0} запись|{0} записи|{0} записей",
        "{0} elemento|{0} elementos",
        "{0} Eintrag|{0} Einträge",
        "{0} élément|{0} éléments"
    ],
    ItemsCountOf => [
        "{0} of {1} item|{0} of {1} items",
        "{0} из {1} записи|{0} из {1} записей|{0} из {1} записей",
        "{0} de {1} elemento|{0} de {1} elementos",
        "{0} von {1} Eintrag|{0} von {1} Einträgen",
        "{0} sur {1} élément|{0} sur {1} éléments"
    ],
    CoversCount => [
        "{0} cover|{0} covers",
        "{0} обложка|{0} обложки|{0} обложек",
        "{0} portada|{0} portadas",
        "{0} Cover|{0} Cover",
        "{0} jaquette|{0} jaquettes"
    ],

    // Toolbar
    AddButton => ["+ Add", "+ Добавить", "+ Añadir", "+ Hinzufügen", "+ Ajouter"],
    AddHover => [
        "Add an item (Ctrl+N)",
        "Добавить запись (Ctrl+N)",
        "Añadir un elemento (Ctrl+N)",
        "Eintrag hinzufügen (Strg+N)",
        "Ajouter un élément (Ctrl+N)"
    ],
    SpentButton => ["Spent", "Траты", "Gastos", "Ausgaben", "Dépenses"],
    SpentHover => [
        "Money spent, per category",
        "Потрачено денег по категориям",
        "Dinero gastado, por categoría",
        "Ausgegebenes Geld je Kategorie",
        "Argent dépensé, par catégorie"
    ],
    BackupMenu => ["Backup", "Резервная копия", "Copia de seguridad", "Sicherung", "Sauvegarde"],
    ExportBackup => [
        "Export backup...",
        "Экспортировать копию...",
        "Exportar copia...",
        "Sicherung exportieren...",
        "Exporter la sauvegarde..."
    ],
    ImportBackup => [
        "Import backup...",
        "Импортировать копию...",
        "Importar copia...",
        "Sicherung importieren...",
        "Importer une sauvegarde..."
    ],
    LanguageHover => ["Language", "Язык", "Idioma", "Sprache", "Langue"],
    SearchHint => [
        "Search this tab (Ctrl+F)",
        "Поиск по вкладке (Ctrl+F)",
        "Buscar en esta pestaña (Ctrl+F)",
        "In diesem Tab suchen (Strg+F)",
        "Rechercher dans cet onglet (Ctrl+F)"
    ],
    SearchHover => [
        "Title, artist / director / author, label / studio / publisher, barcode / ISBN and notes. All words must match.",
        "Название, исполнитель / режиссёр / автор, лейбл / студия / издательство, штрихкод / ISBN и заметки. Должны совпасть все слова.",
        "Título, artista / director / autor, sello / estudio / editorial, código de barras / ISBN y notas. Deben coincidir todas las palabras.",
        "Titel, Künstler / Regisseur / Autor, Label / Studio / Verlag, Barcode / ISBN und Notizen. Alle Wörter müssen passen.",
        "Titre, artiste / réalisateur / auteur, label / studio / éditeur, code-barres / ISBN et notes. Tous les mots doivent correspondre."
    ],
    ClearSmall => ["Clear", "Сбросить", "Borrar", "Leeren", "Effacer"],
    SortLabel => ["Sort", "Сортировка", "Orden", "Sortierung", "Tri"],
    SortNewest => ["Newest added", "Сначала новые", "Más recientes primero", "Zuletzt hinzugefügt", "Ajoutés récemment"],
    SortTitle => ["Title A-Z", "Название А-Я", "Título A-Z", "Titel A-Z", "Titre A-Z"],
    SortPriceLow => [
        "Price: low to high",
        "Цена: по возрастанию",
        "Precio: de menor a mayor",
        "Preis: aufsteigend",
        "Prix : croissant"
    ],
    SortPriceHigh => [
        "Price: high to low",
        "Цена: по убыванию",
        "Precio: de mayor a menor",
        "Preis: absteigend",
        "Prix : décroissant"
    ],
    SortYear => [
        "Year: newest first",
        "Год: сначала новые",
        "Año: más recientes primero",
        "Jahr: neueste zuerst",
        "Année : plus récentes d'abord"
    ],
    DensityCompact => ["Compact", "Компактно", "Compacto", "Kompakt", "Compact"],
    DensityRoomy => ["Roomy", "Просторно", "Amplio", "Geräumig", "Aéré"],
    ViewGrid => ["Grid", "Сетка", "Cuadrícula", "Raster", "Grille"],
    ViewList => ["List", "Список", "Lista", "Liste", "Liste"],
    Dismiss => ["Dismiss", "Закрыть", "Cerrar", "Schließen", "Fermer"],

    // Empty states
    GlyphBook => ["BOOK", "КНИГА", "LIBRO", "BUCH", "LIVRE"],
    NoCdsYet => ["No CDs yet", "Пока нет CD", "Aún no hay CD", "Noch keine CDs", "Aucun CD pour l'instant"],
    NoMoviesYet => [
        "No movies or series yet",
        "Пока нет фильмов и сериалов",
        "Aún no hay películas ni series",
        "Noch keine Filme oder Serien",
        "Aucun film ni série pour l'instant"
    ],
    NoBooksYet => ["No books yet", "Пока нет книг", "Aún no hay libros", "Noch keine Bücher", "Aucun livre pour l'instant"],
    EmptyHint => [
        "Add one by hand, or use Find online in the form to fill it in for you.",
        "Добавьте вручную или нажмите «Найти онлайн» в форме, чтобы заполнить автоматически.",
        "Añade uno a mano, o usa «Buscar en línea» en el formulario para rellenarlo.",
        "Füge einen von Hand hinzu oder nutze „Online suchen“ im Formular, um ihn auszufüllen.",
        "Ajoutez-en un à la main, ou utilisez « Rechercher en ligne » dans le formulaire pour le remplir."
    ],
    NoMatches => [
        "No matches for “{0}”",
        "Ничего не найдено по запросу «{0}»",
        "Sin resultados para «{0}»",
        "Keine Treffer für „{0}“",
        "Aucun résultat pour « {0} »"
    ],
    NoMatchesHint => [
        "Try fewer words, or clear the search.",
        "Попробуйте меньше слов или сбросьте поиск.",
        "Prueba con menos palabras o borra la búsqueda.",
        "Versuche weniger Wörter oder leere die Suche.",
        "Essayez moins de mots, ou effacez la recherche."
    ],
    NothingOwned => [
        "Nothing marked Owned here",
        "Нет записей со статусом «Есть»",
        "Nada marcado como «Tengo» aquí",
        "Hier ist nichts als „Im Besitz“ markiert",
        "Rien de marqué « Possédé » ici"
    ],
    NothingWishlist => [
        "Nothing marked Wishlist here",
        "Нет записей со статусом «Хочу»",
        "Nada marcado como «Deseados» aquí",
        "Hier ist nichts als „Wunschliste“ markiert",
        "Rien de marqué « Souhaité » ici"
    ],
    NothingHint => [
        "Switch the filter to All to see everything in this tab.",
        "Переключите фильтр на «Все», чтобы увидеть всё на этой вкладке.",
        "Cambia el filtro a «Todos» para ver todo en esta pestaña.",
        "Stelle den Filter auf „Alle“, um alles in diesem Tab zu sehen.",
        "Passez le filtre sur « Tous » pour tout voir dans cet onglet."
    ],
    ClearSearch => ["Clear search", "Сбросить поиск", "Borrar búsqueda", "Suche leeren", "Effacer la recherche"],
    AddItemButton => [
        "+ Add item",
        "+ Добавить запись",
        "+ Añadir elemento",
        "+ Eintrag hinzufügen",
        "+ Ajouter un élément"
    ],

    // Add/edit form
    FormAdd => ["Add item", "Новая запись", "Añadir elemento", "Eintrag hinzufügen", "Ajouter un élément"],
    FormEdit => ["Edit item", "Редактирование записи", "Editar elemento", "Eintrag bearbeiten", "Modifier l'élément"],
    LabelTitle => ["Title", "Название", "Título", "Titel", "Titre"],
    LabelArtist => ["Artist", "Исполнитель", "Artista", "Künstler", "Artiste"],
    LabelDirector => ["Director", "Режиссёр", "Director", "Regisseur", "Réalisateur"],
    LabelAuthor => ["Author", "Автор", "Autor", "Autor", "Auteur"],
    LabelYear => ["Year", "Год", "Año", "Jahr", "Année"],
    LabelRecordLabel => ["Label", "Лейбл", "Sello", "Label", "Label"],
    LabelStudio => ["Studio", "Студия", "Estudio", "Studio", "Studio"],
    LabelPublisher => ["Publisher", "Издательство", "Editorial", "Verlag", "Éditeur"],
    LabelFormat => ["Format", "Формат", "Formato", "Format", "Format"],
    LabelStatus => ["Status", "Статус", "Estado", "Status", "Statut"],
    LabelPrice => ["Price", "Цена", "Precio", "Preis", "Prix"],
    LabelStoreLink => ["Store link", "Ссылка на магазин", "Enlace de la tienda", "Shop-Link", "Lien du magasin"],
    LabelCover => ["Cover", "Обложка", "Portada", "Cover", "Jaquette"],
    LabelIsbn => ["ISBN", "ISBN", "ISBN", "ISBN", "ISBN"],
    LabelBarcode => ["Barcode", "Штрихкод", "Código de barras", "Barcode", "Code-barres"],
    LabelNotes => ["Notes", "Заметки", "Notas", "Notizen", "Notes"],
    CurrencyPlaceholder => ["Currency", "Валюта", "Moneda", "Währung", "Devise"],
    CoverHint => [
        "png/jpg file or http(s) link",
        "файл png/jpg или ссылка http(s)",
        "archivo png/jpg o enlace http(s)",
        "png/jpg-Datei oder http(s)-Link",
        "fichier png/jpg ou lien http(s)"
    ],
    Browse => ["Browse…", "Обзор…", "Examinar…", "Durchsuchen…", "Parcourir…"],
    FilterImages => ["Images", "Изображения", "Imágenes", "Bilder", "Images"],
    DownloadingCover => [
        "Downloading cover…",
        "Загрузка обложки…",
        "Descargando portada…",
        "Cover wird heruntergeladen…",
        "Téléchargement de la jaquette…"
    ],
    Save => ["Save", "Сохранить", "Guardar", "Speichern", "Enregistrer"],
    Cancel => ["Cancel", "Отмена", "Cancelar", "Abbrechen", "Annuler"],
    YesDelete => ["Yes, delete", "Да, удалить", "Sí, eliminar", "Ja, löschen", "Oui, supprimer"],
    No => ["No", "Нет", "No", "Nein", "Non"],
    Delete => ["Delete", "Удалить", "Eliminar", "Löschen", "Supprimer"],
    FormatHardcover => ["Hardcover", "Твёрдый переплёт", "Tapa dura", "Gebundene Ausgabe", "Relié"],
    FormatPaperback => ["Paperback", "Мягкая обложка", "Tapa blanda", "Taschenbuch", "Broché"],

    // Validation
    PriceInvalid => [
        "Invalid price, use a format like 12.99",
        "Неверная цена, используйте формат вроде 12.99",
        "Precio no válido, usa un formato como 12.99",
        "Ungültiger Preis, nutze ein Format wie 12.99",
        "Prix invalide, utilisez un format comme 12.99"
    ],
    TitleEmpty => [
        "Title must not be empty",
        "Название не должно быть пустым",
        "El título no puede estar vacío",
        "Der Titel darf nicht leer sein",
        "Le titre ne doit pas être vide"
    ],
    YearInvalid => ["Invalid year", "Неверный год", "Año no válido", "Ungültiges Jahr", "Année invalide"],
    CurrencyRequired => [
        "Set a currency for the price",
        "Укажите валюту для цены",
        "Indica una moneda para el precio",
        "Lege eine Währung für den Preis fest",
        "Indiquez une devise pour le prix"
    ],

    // Online search
    FindMusic => [
        "Find online (MusicBrainz)",
        "Найти онлайн (MusicBrainz)",
        "Buscar en línea (MusicBrainz)",
        "Online suchen (MusicBrainz)",
        "Rechercher en ligne (MusicBrainz)"
    ],
    FindMovie => [
        "Find online (TMDB)",
        "Найти онлайн (TMDB)",
        "Buscar en línea (TMDB)",
        "Online suchen (TMDB)",
        "Rechercher en ligne (TMDB)"
    ],
    FindBook => [
        "Find online (Open Library)",
        "Найти онлайн (Open Library)",
        "Buscar en línea (Open Library)",
        "Online suchen (Open Library)",
        "Rechercher en ligne (Open Library)"
    ],
    HintMusic => [
        "Uses the Barcode, or Title + Artist",
        "По штрихкоду или по названию + исполнителю",
        "Usa el código de barras, o título + artista",
        "Nutzt den Barcode oder Titel + Künstler",
        "Utilise le code-barres, ou titre + artiste"
    ],
    HintMovie => [
        "Movies and series, by Title",
        "Фильмы и сериалы, по названию",
        "Películas y series, por título",
        "Filme und Serien, nach Titel",
        "Films et séries, par titre"
    ],
    HintBook => [
        "Uses the ISBN, or Title + Author",
        "По ISBN или по названию + автору",
        "Usa el ISBN, o título + autor",
        "Nutzt die ISBN oder Titel + Autor",
        "Utilise l'ISBN, ou titre + auteur"
    ],
    ApiKeyButton => ["API key", "API-ключ", "Clave API", "API-Schlüssel", "Clé API"],
    TmdbKeyLabel => ["TMDB API key", "API-ключ TMDB", "Clave API de TMDB", "TMDB-API-Schlüssel", "Clé API TMDB"],
    SaveKey => ["Save key", "Сохранить ключ", "Guardar clave", "Schlüssel speichern", "Enregistrer la clé"],
    GetFreeKey => [
        "Get a free key",
        "Получить бесплатный ключ",
        "Obtener una clave gratis",
        "Kostenlosen Schlüssel holen",
        "Obtenir une clé gratuite"
    ],
    UseButton => ["Use", "Применить", "Usar", "Übernehmen", "Utiliser"],
    BookCredit => [
        "Book data and covers from Open Library",
        "Данные о книгах и обложки: Open Library",
        "Datos de libros y portadas de Open Library",
        "Buchdaten und Cover von Open Library",
        "Données et couvertures des livres : Open Library"
    ],
    EnterTmdbKey => [
        "Enter your TMDB API key first",
        "Сначала введите API-ключ TMDB",
        "Primero introduce tu clave API de TMDB",
        "Gib zuerst deinen TMDB-API-Schlüssel ein",
        "Saisissez d'abord votre clé API TMDB"
    ],
    FillTitleFirst => [
        "Fill in the Title first",
        "Сначала заполните название",
        "Primero rellena el título",
        "Fülle zuerst den Titel aus",
        "Renseignez d'abord le titre"
    ],
    BadTmdbKeyFormat => [
        "That does not look like a TMDB key (letters, digits, dots only)",
        "Это не похоже на ключ TMDB (только буквы, цифры и точки)",
        "Eso no parece una clave de TMDB (solo letras, dígitos y puntos)",
        "Das sieht nicht nach einem TMDB-Schlüssel aus (nur Buchstaben, Ziffern, Punkte)",
        "Cela ne ressemble pas à une clé TMDB (lettres, chiffres et points uniquement)"
    ],
    KeySaved => [
        "Key saved. Press Find online.",
        "Ключ сохранён. Нажмите «Найти онлайн».",
        "Clave guardada. Pulsa «Buscar en línea».",
        "Schlüssel gespeichert. Klicke auf „Online suchen“.",
        "Clé enregistrée. Cliquez sur « Rechercher en ligne »."
    ],
    SearchStopped => [
        "Search stopped unexpectedly",
        "Поиск неожиданно прервался",
        "La búsqueda se detuvo inesperadamente",
        "Die Suche wurde unerwartet beendet",
        "La recherche s'est arrêtée de façon inattendue"
    ],
    NothingFound => [
        "Nothing found. Check the spelling",
        "Ничего не найдено. Проверьте написание",
        "No se encontró nada. Revisa la ortografía",
        "Nichts gefunden. Prüfe die Schreibweise",
        "Aucun résultat. Vérifiez l'orthographe"
    ],
    FirstPublished => [
        "first published {0}",
        "впервые издана в {0}",
        "publicado por primera vez en {0}",
        "erstmals erschienen {0}",
        "première publication : {0}"
    ],
    IsbnLine => ["ISBN {0}", "ISBN {0}", "ISBN {0}", "ISBN {0}", "ISBN {0}"],
    KindMovie => ["Movie", "Фильм", "Película", "Film", "Film"],
    KindTv => ["TV series", "Сериал", "Serie", "Serie", "Série"],
    PickedBook => [
        "Filled in. The year is the first publication year, check it against your edition. The cover is downloaded when you press Save.",
        "Заполнено. Год это год первого издания, сверьте его со своим изданием. Обложка скачается при нажатии «Сохранить».",
        "Rellenado. El año es el de la primera publicación; compáralo con tu edición. La portada se descarga al pulsar «Guardar».",
        "Ausgefüllt. Das Jahr ist das der Erstveröffentlichung, prüfe es anhand deiner Ausgabe. Das Cover wird beim Klick auf „Speichern“ heruntergeladen.",
        "Rempli. L'année est celle de la première publication, comparez-la avec votre édition. La jaquette est téléchargée quand vous cliquez sur « Enregistrer »."
    ],
    PickedDefault => [
        "Filled in. The cover is downloaded when you press Save.",
        "Заполнено. Обложка скачается при нажатии «Сохранить».",
        "Rellenado. La portada se descarga al pulsar «Guardar».",
        "Ausgefüllt. Das Cover wird beim Klick auf „Speichern“ heruntergeladen.",
        "Rempli. La jaquette est téléchargée quand vous cliquez sur « Enregistrer »."
    ],

    // Errors with a prefix (the detail after the colon comes from the system and stays as is)
    CannotOpenDb => [
        "Cannot open database: {0}",
        "Не удаётся открыть базу данных: {0}",
        "No se puede abrir la base de datos: {0}",
        "Die Datenbank kann nicht geöffnet werden: {0}",
        "Impossible d'ouvrir la base de données : {0}"
    ],
    CannotLoadItems => [
        "Cannot load items: {0}",
        "Не удаётся загрузить записи: {0}",
        "No se pueden cargar los elementos: {0}",
        "Einträge können nicht geladen werden: {0}",
        "Impossible de charger les éléments : {0}"
    ],
    CannotLoadTotals => [
        "Cannot load totals: {0}",
        "Не удаётся загрузить суммы: {0}",
        "No se pueden cargar los totales: {0}",
        "Summen können nicht geladen werden: {0}",
        "Impossible de charger les totaux : {0}"
    ],
    CannotDelete => [
        "Cannot delete: {0}",
        "Не удаётся удалить: {0}",
        "No se puede eliminar: {0}",
        "Löschen nicht möglich: {0}",
        "Impossible de supprimer : {0}"
    ],
    DownloadStopped => [
        "Download stopped unexpectedly",
        "Загрузка неожиданно прервалась",
        "La descarga se detuvo inesperadamente",
        "Der Download wurde unerwartet beendet",
        "Le téléchargement s'est arrêté de façon inattendue"
    ],
    CannotSaveSettings => [
        "Cannot save settings: {0}",
        "Не удаётся сохранить настройки: {0}",
        "No se pueden guardar los ajustes: {0}",
        "Einstellungen können nicht gespeichert werden: {0}",
        "Impossible d'enregistrer les réglages : {0}"
    ],

    // Money spent window
    StatsTitle => ["Money spent", "Потрачено", "Dinero gastado", "Ausgegebenes Geld", "Argent dépensé"],
    StatsMusic => ["Music", "Музыка", "Música", "Musik", "Musique"],
    StatsMovies => [
        "Movies & series",
        "Фильмы и сериалы",
        "Películas y series",
        "Filme & Serien",
        "Films et séries"
    ],
    StatsBooks => ["Books", "Книги", "Libros", "Bücher", "Livres"],
    StatsAll => ["All categories", "Все категории", "Todas las categorías", "Alle Kategorien", "Toutes les catégories"],
    StatsNote => [
        "Only items marked Owned count as spent. Currencies are never converted.",
        "Тратами считаются только записи со статусом «Есть». Валюты никогда не конвертируются.",
        "Solo cuentan como gastado los elementos marcados como «Tengo». Las monedas nunca se convierten.",
        "Nur als „Im Besitz“ markierte Einträge zählen als ausgegeben. Währungen werden nie umgerechnet.",
        "Seuls les éléments marqués « Possédé » comptent comme dépensés. Les devises ne sont jamais converties."
    ],
    StatOwned => ["{0} owned", "Есть: {0}", "Tengo: {0}", "Im Besitz: {0}", "Possédé : {0}"],
    StatUnpricedNotCounted => [
        "{0} without a price (not counted)",
        "без цены (не учтено): {0}",
        "sin precio (no se cuentan): {0}",
        "ohne Preis (nicht gezählt): {0}",
        "sans prix (non comptés) : {0}"
    ],
    StatWithoutPrice => ["{0} without a price", "без цены: {0}", "sin precio: {0}", "ohne Preis: {0}", "sans prix : {0}"],
    StatWishlist => ["Wishlist: {0}", "Хочу: {0}", "Deseados: {0}", "Wunschliste: {0}", "Souhaité : {0}"],
    NoCurrency => ["(no currency)", "(без валюты)", "(sin moneda)", "(ohne Währung)", "(sans devise)"],

    // Backup
    FilterBackupZip => [
        "Backup (ZIP)",
        "Резервная копия (ZIP)",
        "Copia de seguridad (ZIP)",
        "Sicherung (ZIP)",
        "Sauvegarde (ZIP)"
    ],
    SavingBackup => [
        "Saving the backup...",
        "Сохранение резервной копии...",
        "Guardando la copia...",
        "Sicherung wird gespeichert...",
        "Enregistrement de la sauvegarde..."
    ],
    ReadingBackup => [
        "Reading the backup...",
        "Чтение резервной копии...",
        "Leyendo la copia...",
        "Sicherung wird gelesen...",
        "Lecture de la sauvegarde..."
    ],
    CannotReadLibrary => [
        "Cannot read the library: {0}",
        "Не удаётся прочитать библиотеку: {0}",
        "No se puede leer la biblioteca: {0}",
        "Die Bibliothek kann nicht gelesen werden: {0}",
        "Impossible de lire la bibliothèque : {0}"
    ],
    BackupStopped => [
        "The backup stopped unexpectedly",
        "Работа с резервной копией неожиданно прервалась",
        "La copia se detuvo inesperadamente",
        "Der Vorgang wurde unerwartet beendet",
        "La sauvegarde s'est arrêtée de façon inattendue"
    ],
    BackupFinished => [
        "Backup finished",
        "Резервная копия готова",
        "Copia terminada",
        "Sicherung abgeschlossen",
        "Sauvegarde terminée"
    ],
    ImportFailed => [
        "Import failed, nothing was added: {0}",
        "Импорт не удался, ничего не добавлено: {0}",
        "La importación falló, no se añadió nada: {0}",
        "Import fehlgeschlagen, nichts wurde hinzugefügt: {0}",
        "L'importation a échoué, rien n'a été ajouté : {0}"
    ],
    BackupSaved => [
        "Backup saved to {0}: {1}, {2}.",
        "Резервная копия сохранена в {0}: {1}, {2}.",
        "Copia guardada en {0}: {1}, {2}.",
        "Sicherung gespeichert in {0}: {1}, {2}.",
        "Sauvegarde enregistrée dans {0} : {1}, {2}."
    ],
    CoversNotIncluded => [
        "{0} cover was not included (file missing).|{0} covers were not included (file missing).",
        "{0} обложка не включена (файл не найден).|{0} обложки не включены (файл не найден).|{0} обложек не включено (файл не найден).",
        "{0} portada no se incluyó (falta el archivo).|{0} portadas no se incluyeron (faltan los archivos).",
        "{0} Cover wurde nicht aufgenommen (Datei fehlt).|{0} Cover wurden nicht aufgenommen (Dateien fehlen).",
        "{0} jaquette n'a pas été incluse (fichier introuvable).|{0} jaquettes n'ont pas été incluses (fichiers introuvables)."
    ],
    NothingToImport => [
        "Nothing new to import.",
        "Нет ничего нового для импорта.",
        "No hay nada nuevo que importar.",
        "Nichts Neues zu importieren.",
        "Rien de nouveau à importer."
    ],
    ImportedItems => [
        "Imported {0} item.|Imported {0} items.",
        "Импортирована {0} запись.|Импортировано {0} записи.|Импортировано {0} записей.",
        "Se importó {0} elemento.|Se importaron {0} elementos.",
        "{0} Eintrag importiert.|{0} Einträge importiert.",
        "{0} élément importé.|{0} éléments importés."
    ],
    DuplicatesSkipped => [
        "{0} item was already in the library, skipped.|{0} items were already in the library, skipped.",
        "{0} запись уже есть в библиотеке, пропущена.|{0} записи уже есть в библиотеке, пропущены.|{0} записей уже есть в библиотеке, пропущено.",
        "{0} elemento ya estaba en la biblioteca y se omitió.|{0} elementos ya estaban en la biblioteca y se omitieron.",
        "{0} Eintrag war bereits in der Bibliothek und wurde übersprungen.|{0} Einträge waren bereits in der Bibliothek und wurden übersprungen.",
        "{0} élément était déjà dans la bibliothèque, ignoré.|{0} éléments étaient déjà dans la bibliothèque, ignorés."
    ],
    InvalidEntries => [
        "{0} entry in the file could not be read, skipped.|{0} entries in the file could not be read, skipped.",
        "{0} запись в файле не удалось прочитать, пропущена.|{0} записи в файле не удалось прочитать, пропущены.|{0} записей в файле не удалось прочитать, пропущено.",
        "{0} entrada del archivo no se pudo leer y se omitió.|{0} entradas del archivo no se pudieron leer y se omitieron.",
        "{0} Eintrag in der Datei war nicht lesbar und wurde übersprungen.|{0} Einträge in der Datei waren nicht lesbar und wurden übersprungen.",
        "{0} entrée du fichier n'a pas pu être lue, ignorée.|{0} entrées du fichier n'ont pas pu être lues, ignorées."
    ],
    CoversNotRestored => [
        "{0} cover could not be restored.|{0} covers could not be restored.",
        "{0} обложку не удалось восстановить.|{0} обложки не удалось восстановить.|{0} обложек не удалось восстановить.",
        "{0} portada no se pudo restaurar.|{0} portadas no se pudieron restaurar.",
        "{0} Cover konnte nicht wiederhergestellt werden.|{0} Cover konnten nicht wiederhergestellt werden.",
        "{0} jaquette n'a pas pu être restaurée.|{0} jaquettes n'ont pas pu être restaurées."
    ],
    BkCannotSave => [
        "Cannot save backup: {0}",
        "Не удаётся сохранить резервную копию: {0}",
        "No se puede guardar la copia: {0}",
        "Die Sicherung kann nicht gespeichert werden: {0}",
        "Impossible d'enregistrer la sauvegarde : {0}"
    ],
    BkCannotWrite => [
        "Cannot write backup: {0}",
        "Не удаётся записать резервную копию: {0}",
        "No se puede escribir la copia: {0}",
        "Die Sicherung kann nicht geschrieben werden: {0}",
        "Impossible d'écrire la sauvegarde : {0}"
    ],
    BkCannotOpenFile => [
        "Cannot open the file: {0}",
        "Не удаётся открыть файл: {0}",
        "No se puede abrir el archivo: {0}",
        "Die Datei kann nicht geöffnet werden: {0}",
        "Impossible d'ouvrir le fichier : {0}"
    ],
    BkNotZip => [
        "This is not a Disc Library backup (not a ZIP archive)",
        "Это не резервная копия Disc Library (это не ZIP-архив)",
        "Esto no es una copia de Disc Library (no es un archivo ZIP)",
        "Das ist keine Disc-Library-Sicherung (kein ZIP-Archiv)",
        "Ce n'est pas une sauvegarde de Disc Library (pas une archive ZIP)"
    ],
    BkJsonMissing => [
        "This is not a Disc Library backup ({0} is missing)",
        "Это не резервная копия Disc Library (нет файла {0})",
        "Esto no es una copia de Disc Library (falta {0})",
        "Das ist keine Disc-Library-Sicherung ({0} fehlt)",
        "Ce n'est pas une sauvegarde de Disc Library ({0} est manquant)"
    ],
    BkCannotReadJson => [
        "Cannot read {0}: {1}",
        "Не удаётся прочитать {0}: {1}",
        "No se puede leer {0}: {1}",
        "{0} kann nicht gelesen werden: {1}",
        "Impossible de lire {0} : {1}"
    ],
    BkJsonTooLarge => [
        "{0} is too large",
        "Файл {0} слишком большой",
        "{0} es demasiado grande",
        "{0} ist zu groß",
        "{0} est trop volumineux"
    ],
    BkJsonDamaged => [
        "{0} is damaged: {1}",
        "Файл {0} повреждён: {1}",
        "{0} está dañado: {1}",
        "{0} ist beschädigt: {1}",
        "{0} est endommagé : {1}"
    ],
    BkNotBackup => [
        "This is not a Disc Library backup",
        "Это не резервная копия Disc Library",
        "Esto no es una copia de Disc Library",
        "Das ist keine Disc-Library-Sicherung",
        "Ce n'est pas une sauvegarde de Disc Library"
    ],
    BkNewer => [
        "This backup was made by a newer version of the app. Update the app first",
        "Эта копия создана более новой версией приложения. Сначала обновите приложение",
        "Esta copia fue creada por una versión más reciente de la aplicación. Actualiza la aplicación primero",
        "Diese Sicherung stammt von einer neueren Version der App. Aktualisiere zuerst die App",
        "Cette sauvegarde a été créée par une version plus récente de l'application. Mettez d'abord l'application à jour"
    ],
    BkNoVersion => [
        "{0} has no valid format version",
        "В файле {0} нет допустимой версии формата",
        "{0} no tiene una versión de formato válida",
        "{0} enthält keine gültige Formatversion",
        "{0} n'a pas de version de format valide"
    ],
    BkNoItemList => [
        "{0} has no item list",
        "В файле {0} нет списка записей",
        "{0} no tiene lista de elementos",
        "{0} enthält keine Eintragsliste",
        "{0} ne contient pas de liste d'éléments"
    ],

    // Covers
    CoverNotSupported => [
        "Only PNG and JPEG covers are supported",
        "Поддерживаются только обложки PNG и JPEG",
        "Solo se admiten portadas PNG y JPEG",
        "Es werden nur PNG- und JPEG-Cover unterstützt",
        "Seules les jaquettes PNG et JPEG sont prises en charge"
    ],
    CoverNotFound => [
        "No cover found at that address (HTTP 404)",
        "По этому адресу обложки нет (HTTP 404)",
        "No hay ninguna portada en esa dirección (HTTP 404)",
        "Unter dieser Adresse gibt es kein Cover (HTTP 404)",
        "Aucune jaquette à cette adresse (HTTP 404)"
    ],
    CoverCannotCreateFolder => [
        "Cannot create covers folder: {0}",
        "Не удаётся создать папку обложек: {0}",
        "No se puede crear la carpeta de portadas: {0}",
        "Der Cover-Ordner kann nicht erstellt werden: {0}",
        "Impossible de créer le dossier des jaquettes : {0}"
    ],
    CoverCannotSave => [
        "Cannot save cover: {0}",
        "Не удаётся сохранить обложку: {0}",
        "No se puede guardar la portada: {0}",
        "Das Cover kann nicht gespeichert werden: {0}",
        "Impossible d'enregistrer la jaquette : {0}"
    ],
    CoverCannotRead => [
        "Cannot read cover file: {0}",
        "Не удаётся прочитать файл обложки: {0}",
        "No se puede leer el archivo de la portada: {0}",
        "Die Cover-Datei kann nicht gelesen werden: {0}",
        "Impossible de lire le fichier de la jaquette : {0}"
    ],
    CoverFileTooLarge => [
        "Cover file is too large (limit 15 MB)",
        "Файл обложки слишком большой (лимит 15 МБ)",
        "El archivo de la portada es demasiado grande (límite: 15 MB)",
        "Die Cover-Datei ist zu groß (Limit 15 MB)",
        "Le fichier de la jaquette est trop volumineux (limite : 15 Mo)"
    ],
    DownloadFailed => [
        "Download failed: {0}",
        "Загрузка не удалась: {0}",
        "La descarga falló: {0}",
        "Download fehlgeschlagen: {0}",
        "Échec du téléchargement : {0}"
    ],
    ImageTooLarge => [
        "Image is too large (limit 15 MB)",
        "Изображение слишком большое (лимит 15 МБ)",
        "La imagen es demasiado grande (límite: 15 MB)",
        "Das Bild ist zu groß (Limit 15 MB)",
        "L'image est trop volumineuse (limite : 15 Mo)"
    ],

    // Catalog services (MusicBrainz, TMDB, Open Library)
    BarcodeDigits => [
        "Barcode must be 8 to 14 digits",
        "Штрихкод должен состоять из 8–14 цифр",
        "El código de barras debe tener de 8 a 14 dígitos",
        "Der Barcode muss 8 bis 14 Ziffern haben",
        "Le code-barres doit comporter de 8 à 14 chiffres"
    ],
    FillBarcodeOrTitle => [
        "Fill in the Barcode or the Title first",
        "Сначала заполните штрихкод или название",
        "Primero rellena el código de barras o el título",
        "Fülle zuerst Barcode oder Titel aus",
        "Renseignez d'abord le code-barres ou le titre"
    ],
    InvalidIsbn => [
        "Invalid ISBN: expected 10 or 13 digits with a correct check digit",
        "Неверный ISBN: нужно 10 или 13 цифр с правильной контрольной цифрой",
        "ISBN no válido: se esperan 10 o 13 dígitos con un dígito de control correcto",
        "Ungültige ISBN: erwartet werden 10 oder 13 Ziffern mit korrekter Prüfziffer",
        "ISBN invalide : 10 ou 13 chiffres avec une clé de contrôle correcte attendus"
    ],
    FillIsbnOrTitle => [
        "Fill in the ISBN or the Title first",
        "Сначала заполните ISBN или название",
        "Primero rellena el ISBN o el título",
        "Fülle zuerst ISBN oder Titel aus",
        "Renseignez d'abord l'ISBN ou le titre"
    ],
    ApiBusy => [
        "{0} is busy or rate-limited. Wait a few seconds and try again",
        "{0} перегружен или ограничил частоту запросов. Подождите несколько секунд и повторите",
        "{0} está ocupado o limitó las peticiones. Espera unos segundos e inténtalo de nuevo",
        "{0} ist ausgelastet oder hat die Anfragen begrenzt. Warte einige Sekunden und versuche es erneut",
        "{0} est occupé ou limite les requêtes. Patientez quelques secondes et réessayez"
    ],
    ApiHttp => [
        "{0} answered with HTTP {1}",
        "{0} ответил с кодом HTTP {1}",
        "{0} respondió con HTTP {1}",
        "{0} antwortete mit HTTP {1}",
        "{0} a répondu par HTTP {1}"
    ],
    ApiCannotReach => [
        "Cannot reach {0}: {1}",
        "Не удаётся связаться с {0}: {1}",
        "No se puede conectar con {0}: {1}",
        "{0} ist nicht erreichbar: {1}",
        "Impossible de joindre {0} : {1}"
    ],
    ApiCannotRead => [
        "Cannot read the {0} response: {1}",
        "Не удаётся прочитать ответ {0}: {1}",
        "No se puede leer la respuesta de {0}: {1}",
        "Die Antwort von {0} kann nicht gelesen werden: {1}",
        "Impossible de lire la réponse de {0} : {1}"
    ],
    ApiUnexpected => [
        "Unexpected {0} response: {1}",
        "Неожиданный ответ {0}: {1}",
        "Respuesta inesperada de {0}: {1}",
        "Unerwartete Antwort von {0}: {1}",
        "Réponse inattendue de {0} : {1}"
    ],
    ApiNoResultList => [
        "Unexpected {0} response: no result list",
        "Неожиданный ответ {0}: нет списка результатов",
        "Respuesta inesperada de {0}: sin lista de resultados",
        "Unerwartete Antwort von {0}: keine Ergebnisliste",
        "Réponse inattendue de {0} : pas de liste de résultats"
    ],
    TmdbKeyInvalid => [
        "The TMDB API key looks invalid",
        "API-ключ TMDB выглядит неверным",
        "La clave API de TMDB parece no válida",
        "Der TMDB-API-Schlüssel sieht ungültig aus",
        "La clé API TMDB semble invalide"
    ],
    TmdbRejected => [
        "TMDB rejected the API key. Check it with the API key button",
        "TMDB отклонил API-ключ. Проверьте его кнопкой «API-ключ»",
        "TMDB rechazó la clave API. Revísala con el botón «Clave API»",
        "TMDB hat den API-Schlüssel abgelehnt. Prüfe ihn mit der Schaltfläche „API-Schlüssel“",
        "TMDB a refusé la clé API. Vérifiez-la avec le bouton « Clé API »"
    ],
    TmdbRateLimit => [
        "TMDB rate limit reached. Try again in a moment",
        "Достигнут лимит запросов TMDB. Повторите чуть позже",
        "Se alcanzó el límite de peticiones de TMDB. Inténtalo de nuevo en un momento",
        "Das Anfragelimit von TMDB ist erreicht. Versuche es gleich noch einmal",
        "Limite de requêtes TMDB atteinte. Réessayez dans un instant"
    ],
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn placeholders(s: &str) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        let mut rest = s;
        while let Some(start) = rest.find('{') {
            let tail = &rest[start + 1..];
            let Some(end) = tail.find('}') else { break };
            let inner = &tail[..end];
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                set.insert(inner.to_string());
            }
            rest = &tail[end + 1..];
        }
        set
    }

    #[test]
    fn every_message_has_text_in_every_language() {
        for &msg in Msg::ALL {
            for lang in Lang::ALL {
                assert!(!text(lang, msg).trim().is_empty(), "{msg:?} is empty in {}", lang.code());
            }
        }
    }

    #[test]
    fn placeholders_match_across_languages() {
        for &msg in Msg::ALL {
            let reference = placeholders(text(Lang::En, msg));
            for lang in Lang::ALL {
                assert_eq!(placeholders(text(lang, msg)), reference, "{msg:?} differs in {}", lang.code());
            }
        }
    }

    #[test]
    fn plural_forms_are_complete() {
        for &msg in Msg::ALL {
            let plural = text(Lang::En, msg).contains('|');
            for lang in Lang::ALL {
                let forms = text(lang, msg).split('|').count();
                let expected = match (plural, lang) {
                    (false, _) => 1,
                    (true, Lang::Ru) => 3,
                    (true, _) => 2,
                };
                assert_eq!(forms, expected, "{msg:?} has {forms} forms in {}", lang.code());
            }
        }
    }

    #[test]
    fn russian_plural_rule() {
        let idx = |n| plural_index(Lang::Ru, n);
        assert_eq!([idx(0), idx(1), idx(2), idx(4), idx(5)], [2, 0, 1, 1, 2]);
        assert_eq!([idx(11), idx(12), idx(14), idx(21), idx(22), idx(25), idx(111)], [2, 2, 2, 0, 1, 2, 2]);
    }

    #[test]
    fn other_plural_rules() {
        assert_eq!([plural_index(Lang::En, 0), plural_index(Lang::En, 1), plural_index(Lang::En, 2)], [1, 0, 1]);
        assert_eq!([plural_index(Lang::Fr, 0), plural_index(Lang::Fr, 1), plural_index(Lang::Fr, 2)], [0, 0, 1]);
    }

    #[test]
    fn plural_text_picks_the_form() {
        assert_eq!(plural_text(Lang::En, Msg::ItemsCount, 1, &[&1]), "1 item");
        assert_eq!(plural_text(Lang::En, Msg::ItemsCount, 5, &[&5]), "5 items");
        assert_eq!(plural_text(Lang::Ru, Msg::ItemsCount, 3, &[&3]), "3 записи");
        assert_eq!(plural_text(Lang::Ru, Msg::ItemsCount, 21, &[&21]), "21 запись");
        assert_eq!(plural_text(Lang::Ru, Msg::ItemsCountOf, 7, &[&2, &7]), "2 из 7 записей");
        assert_eq!(plural_text(Lang::Fr, Msg::ItemsCount, 0, &[&0]), "0 élément");
    }

    #[test]
    fn fill_replaces_once_and_keeps_foreign_braces() {
        assert_eq!(fill("a {0} b {1}", &[&"x{1}", &"y"]), "a x{1} b y");
        assert_eq!(fill("{0} {2} {x} {", &[&1]), "1 {2} {x} {");
    }

    #[test]
    fn language_codes() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code(" RU-ru "), Some(Lang::Ru));
        assert_eq!(Lang::from_code("de_AT"), Some(Lang::De));
        assert_eq!(Lang::from_code("xx"), None);
        assert_eq!(Lang::from_code(""), None);
    }

    #[test]
    fn default_language_is_english() {
        assert_eq!(text(Lang::En, Msg::Save), "Save");
    }
}
