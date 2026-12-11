//! Search and sorting of the item list. Pure functions, no UI.

use std::cmp::Ordering;

use crate::i18n::{tr, Msg};
use crate::models::Item;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    #[default]
    Newest,
    Title,
    PriceLow,
    PriceHigh,
    YearNewest,
}

impl SortKey {
    pub const ALL: [SortKey; 5] =
        [SortKey::Newest, SortKey::Title, SortKey::PriceLow, SortKey::PriceHigh, SortKey::YearNewest];

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Newest => tr(Msg::SortNewest),
            SortKey::Title => tr(Msg::SortTitle),
            SortKey::PriceLow => tr(Msg::SortPriceLow),
            SortKey::PriceHigh => tr(Msg::SortPriceHigh),
            SortKey::YearNewest => tr(Msg::SortYear),
        }
    }

    /// Stable name used in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            SortKey::Newest => "newest",
            SortKey::Title => "title",
            SortKey::PriceLow => "price_low",
            SortKey::PriceHigh => "price_high",
            SortKey::YearNewest => "year",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        SortKey::ALL.into_iter().find(|k| k.id() == id)
    }
}

/// True if every word of the query occurs, ignoring case, in the title, creator, label or studio,
/// barcode (ISBN) or notes. An empty query matches everything.
pub fn matches(item: &Item, query: &str) -> bool {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return true;
    }
    let d = &item.data;
    let haystack = [Some(d.title.as_str()), d.creator.as_deref(), d.label_or_studio.as_deref(), d.barcode.as_deref(), d.notes.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
    words.iter().all(|w| haystack.contains(w.as_str()))
}

/// Currency and price of an item, if it has a price. Prices in different currencies are never
/// compared by amount, so the currency comes first in the sort key.
fn price_key(item: &Item) -> Option<(String, i64)> {
    let d = &item.data;
    d.price_minor.map(|p| (d.currency.as_deref().unwrap_or("").to_uppercase(), p))
}

fn newest_first(a: &Item, b: &Item) -> Ordering {
    b.added_at.cmp(&a.added_at).then(b.id.cmp(&a.id))
}

/// Orders two items. Items without a price (or a year) always go last.
pub fn compare(key: SortKey, a: &Item, b: &Item) -> Ordering {
    match key {
        SortKey::Newest => newest_first(a, b),
        SortKey::Title => {
            a.data.title.to_lowercase().cmp(&b.data.title.to_lowercase()).then_with(|| newest_first(a, b))
        }
        SortKey::PriceLow | SortKey::PriceHigh => match (price_key(a), price_key(b)) {
            (Some((ca, pa)), Some((cb, pb))) => {
                let by_price = if key == SortKey::PriceHigh { pb.cmp(&pa) } else { pa.cmp(&pb) };
                ca.cmp(&cb).then(by_price).then_with(|| newest_first(a, b))
            }
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => newest_first(a, b),
        },
        SortKey::YearNewest => match (a.data.year, b.data.year) {
            (Some(ya), Some(yb)) => yb.cmp(&ya).then_with(|| newest_first(a, b)),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => newest_first(a, b),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ItemData;

    fn item(id: i64, title: &str) -> Item {
        Item {
            id,
            added_at: format!("2026-01-{id:02}T00:00:00Z"),
            data: ItemData { title: title.into(), ..ItemData::default() },
        }
    }

    fn priced(id: i64, title: &str, price: Option<i64>, currency: &str) -> Item {
        let mut i = item(id, title);
        i.data.price_minor = price;
        i.data.currency = Some(currency.into());
        i
    }

    fn order(key: SortKey, mut items: Vec<Item>) -> Vec<i64> {
        items.sort_by(|a, b| compare(key, a, b));
        items.into_iter().map(|i| i.id).collect()
    }

    #[test]
    fn empty_query_matches_everything() {
        assert!(matches(&item(1, "Dune"), ""));
        assert!(matches(&item(1, "Dune"), "   "));
    }

    #[test]
    fn matches_all_words_in_any_field_ignoring_case() {
        let mut i = item(1, "Crazy World");
        i.data.creator = Some("Scorpions".into());
        i.data.label_or_studio = Some("Vertigo".into());
        i.data.barcode = Some("0042284215720".into());
        i.data.notes = Some("Remastered".into());
        assert!(matches(&i, "crazy"));
        assert!(matches(&i, "SCORP world"));
        assert!(matches(&i, "vertigo 0042284"));
        assert!(matches(&i, "remaster"));
        assert!(!matches(&i, "crazy queen")); // every word must match
        assert!(!matches(&i, "xyz"));
    }

    #[test]
    fn matching_handles_non_latin_text() {
        let mut i = item(1, "Мастер и Маргарита");
        i.data.creator = Some("Михаил Булгаков".into());
        assert!(matches(&i, "маргарита"));
        assert!(matches(&i, "БУЛГАКОВ мастер"));
        assert!(!matches(&i, "толстой"));
    }

    #[test]
    fn sorts_newest_first_by_default() {
        let items = vec![item(1, "a"), item(3, "c"), item(2, "b")];
        assert_eq!(order(SortKey::Newest, items), vec![3, 2, 1]);
    }

    #[test]
    fn sorts_titles_ignoring_case() {
        let items = vec![item(1, "banana"), item(2, "Apple"), item(3, "cherry")];
        assert_eq!(order(SortKey::Title, items), vec![2, 1, 3]);
    }

    #[test]
    fn sorts_prices_with_unpriced_last() {
        let items = vec![
            priced(1, "a", Some(1500), "EUR"),
            priced(2, "b", None, "EUR"),
            priced(3, "c", Some(500), "EUR"),
            priced(4, "d", Some(900), "EUR"),
        ];
        assert_eq!(order(SortKey::PriceLow, items.clone()), vec![3, 4, 1, 2]);
        assert_eq!(order(SortKey::PriceHigh, items), vec![1, 4, 3, 2]);
    }

    #[test]
    fn price_sort_groups_currencies_instead_of_comparing_amounts() {
        let items = vec![
            priced(1, "a", Some(10_000), "EUR"),
            priced(2, "b", Some(500), "USD"),
            priced(3, "c", Some(700), "eur"), // case does not split a currency
        ];
        assert_eq!(order(SortKey::PriceLow, items), vec![3, 1, 2]);
    }

    #[test]
    fn sorts_years_with_missing_last() {
        let mut a = item(1, "a");
        a.data.year = Some(1990);
        let mut b = item(2, "b");
        b.data.year = Some(2005);
        let c = item(3, "c");
        assert_eq!(order(SortKey::YearNewest, vec![a, c, b]), vec![2, 1, 3]);
    }

    #[test]
    fn sort_ids_round_trip() {
        for key in SortKey::ALL {
            assert_eq!(SortKey::from_id(key.id()), Some(key));
        }
        assert_eq!(SortKey::from_id("nonsense"), None);
    }
}
