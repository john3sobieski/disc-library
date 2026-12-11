//! Money totals per category. Only the prices the user typed are summed, and amounts in
//! different currencies are never added together or converted.

use std::collections::BTreeMap;

use crate::form::format_price;
use crate::i18n::{tr, Msg};
use crate::models::{Category, Item, ItemData, Status};

/// Totals for one category. Keys of the maps are upper-case currency codes, `""` means
/// "price without a currency" (possible only in old data).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CategoryStats {
    pub owned_count: usize,
    /// Owned items without a price: they are not part of `spent`.
    pub owned_unpriced: usize,
    pub spent: BTreeMap<String, i64>,
    pub wishlist_count: usize,
    pub wishlist_unpriced: usize,
    pub wishlist: BTreeMap<String, i64>,
}

fn add_to(map: &mut BTreeMap<String, i64>, currency: &str, minor: i64) {
    let slot = map.entry(currency.to_string()).or_insert(0);
    *slot = slot.saturating_add(minor);
}

impl CategoryStats {
    fn add(&mut self, d: &ItemData) {
        let (count, unpriced, sums) = match d.status {
            Status::Owned => (&mut self.owned_count, &mut self.owned_unpriced, &mut self.spent),
            Status::Wishlist => (&mut self.wishlist_count, &mut self.wishlist_unpriced, &mut self.wishlist),
        };
        *count += 1;
        match d.price_minor {
            Some(p) => add_to(sums, &d.currency.as_deref().unwrap_or("").trim().to_uppercase(), p),
            None => *unpriced += 1,
        }
    }

    fn merge(&mut self, other: &CategoryStats) {
        self.owned_count += other.owned_count;
        self.owned_unpriced += other.owned_unpriced;
        self.wishlist_count += other.wishlist_count;
        self.wishlist_unpriced += other.wishlist_unpriced;
        for (c, v) in &other.spent {
            add_to(&mut self.spent, c, *v);
        }
        for (c, v) in &other.wishlist {
            add_to(&mut self.wishlist, c, *v);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stats {
    pub music: CategoryStats,
    pub movie: CategoryStats,
    pub book: CategoryStats,
}

impl Stats {
    pub fn category(&self, category: Category) -> &CategoryStats {
        match category {
            Category::Music => &self.music,
            Category::Movie => &self.movie,
            Category::Book => &self.book,
        }
    }

    /// All categories together (still one amount per currency).
    pub fn overall(&self) -> CategoryStats {
        let mut all = self.music.clone();
        all.merge(&self.movie);
        all.merge(&self.book);
        all
    }
}

/// Sums the given items, whatever their category.
pub fn compute(items: &[Item]) -> Stats {
    let mut stats = Stats::default();
    for item in items {
        let target = match item.data.category {
            Category::Music => &mut stats.music,
            Category::Movie => &mut stats.movie,
            Category::Book => &mut stats.book,
        };
        target.add(&item.data);
    }
    stats
}

/// "19.99 EUR", or "19.99 (no currency)" for old data without a currency.
pub fn amount_text(currency: &str, minor: i64) -> String {
    if currency.is_empty() {
        format!("{} {}", format_price(minor, None), tr(Msg::NoCurrency))
    } else {
        format_price(minor, Some(currency))
    }
}

/// One text line per currency, alphabetical, the "no currency" line last.
pub fn lines(map: &BTreeMap<String, i64>) -> Vec<String> {
    let known = map.iter().filter(|(c, _)| !c.is_empty());
    let unknown = map.iter().filter(|(c, _)| c.is_empty());
    known.chain(unknown).map(|(c, v)| amount_text(c, *v)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(category: Category, status: Status, price: Option<i64>, currency: Option<&str>) -> Item {
        Item {
            id: 1,
            added_at: String::new(),
            data: ItemData {
                category,
                status,
                title: "x".into(),
                price_minor: price,
                currency: currency.map(String::from),
                ..ItemData::default()
            },
        }
    }

    #[test]
    fn empty_collection_has_no_totals() {
        let s = compute(&[]);
        assert_eq!(s, Stats::default());
        assert!(lines(&s.overall().spent).is_empty());
    }

    #[test]
    fn spent_counts_only_owned_items_per_category() {
        let items = vec![
            item(Category::Music, Status::Owned, Some(1299), Some("EUR")),
            item(Category::Music, Status::Owned, Some(801), Some("EUR")),
            item(Category::Music, Status::Wishlist, Some(5000), Some("EUR")),
            item(Category::Movie, Status::Owned, Some(2000), Some("EUR")),
            item(Category::Book, Status::Owned, Some(1500), Some("EUR")),
        ];
        let s = compute(&items);
        assert_eq!(s.music.spent["EUR"], 2100);
        assert_eq!(s.music.owned_count, 2);
        assert_eq!(s.music.wishlist["EUR"], 5000);
        assert_eq!(s.music.wishlist_count, 1);
        assert_eq!(s.movie.spent["EUR"], 2000);
        assert_eq!(s.book.spent["EUR"], 1500);
        assert!(s.book.wishlist.is_empty());
        assert_eq!(s.category(Category::Book), &s.book);
    }

    #[test]
    fn currencies_are_never_mixed() {
        let items = vec![
            item(Category::Movie, Status::Owned, Some(1000), Some("EUR")),
            item(Category::Movie, Status::Owned, Some(1000), Some("usd")),
            item(Category::Movie, Status::Owned, Some(250), Some(" eur ")),
        ];
        let s = compute(&items);
        assert_eq!(s.movie.spent.len(), 2);
        assert_eq!(s.movie.spent["EUR"], 1250);
        assert_eq!(s.movie.spent["USD"], 1000);
    }

    #[test]
    fn unpriced_items_are_counted_but_not_summed() {
        let items = vec![
            item(Category::Book, Status::Owned, None, Some("EUR")),
            item(Category::Book, Status::Owned, Some(700), Some("EUR")),
            item(Category::Book, Status::Wishlist, None, None),
        ];
        let s = compute(&items);
        assert_eq!((s.book.owned_count, s.book.owned_unpriced), (2, 1));
        assert_eq!(s.book.spent["EUR"], 700);
        assert_eq!((s.book.wishlist_count, s.book.wishlist_unpriced), (1, 1));
        assert!(s.book.wishlist.is_empty());
    }

    #[test]
    fn overall_adds_categories_per_currency() {
        let items = vec![
            item(Category::Music, Status::Owned, Some(1000), Some("EUR")),
            item(Category::Movie, Status::Owned, Some(2000), Some("EUR")),
            item(Category::Book, Status::Owned, Some(300), Some("USD")),
            item(Category::Book, Status::Owned, None, None),
            item(Category::Book, Status::Wishlist, Some(900), Some("EUR")),
        ];
        let all = compute(&items).overall();
        assert_eq!(all.spent["EUR"], 3000);
        assert_eq!(all.spent["USD"], 300);
        assert_eq!((all.owned_count, all.owned_unpriced), (4, 1));
        assert_eq!(all.wishlist["EUR"], 900);
    }

    #[test]
    fn price_without_currency_goes_last_and_is_labelled() {
        let items = vec![
            item(Category::Music, Status::Owned, Some(500), None),
            item(Category::Music, Status::Owned, Some(1999), Some("EUR")),
            item(Category::Music, Status::Owned, Some(100), Some("AUD")),
        ];
        let s = compute(&items);
        assert_eq!(lines(&s.music.spent), vec!["1.00 AUD", "19.99 EUR", "5.00 (no currency)"]);
    }

    #[test]
    fn sums_do_not_overflow() {
        let items = vec![
            item(Category::Music, Status::Owned, Some(i64::MAX), Some("EUR")),
            item(Category::Music, Status::Owned, Some(10), Some("EUR")),
        ];
        assert_eq!(compute(&items).music.spent["EUR"], i64::MAX);
    }
}
