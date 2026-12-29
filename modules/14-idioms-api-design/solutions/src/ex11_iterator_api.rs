//! # ex11 — Iterators in APIs
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** an `Inventory` that exposes its contents through iterators instead of handing out
//! `&Vec<Item>` or allocating `Vec`s for every query.
//!
//! * `iter()` / `iter_mut()` return the **concrete** slice iterators (they're nameable and carry
//!   `DoubleEndedIterator + ExactSizeIterator`).
//! * filtered views (`in_stock`, `in_category`, `names`) return `impl Iterator<Item = ...>`: the
//!   closure type can't be named, and callers shouldn't care.
//! * `remove_sold_out` returns the removed items as a `Vec` (they're owned and leave the inventory).
//! * Implement `IntoIterator` for `&Inventory`, `&mut Inventory`, `Inventory`, plus
//!   `FromIterator<Item>` and `Extend<Item>`.
//!
//! **Edition 2024 note:** a return-position `impl Trait` now captures every in-scope generic
//! parameter, *including lifetimes*, so `fn in_stock(&self) -> impl Iterator<Item = &Item>` needs
//! no `+ '_`. (In 2021 you had to write `+ '_`.) Use `+ use<..>` to capture *less*.
//!
//! **Concepts:** RPIT, closures capturing `Copy` arguments by `move`, `filter`/`map`/`sum`,
//! `Vec::extract_if`, collection traits (C-COLLECT, C-ITER).
//!
//! **Hints (progressive):**
//! 1. `in_category(&self, c: Category)` must `move` `c` into the closure, or the closure would
//!    borrow a local that dies when the function returns.
//! 2. `total_value_cents`: `self.iter().map(|i| u64::from(i.qty) * i.price_cents).sum()`.
//! 3. `remove_sold_out`: `self.items.extract_if(.., |i| i.qty == 0).collect()` (stable since
//!    1.87), or `retain` + a second pass.
//! 4. `restock_all(&mut self, n)`: use `iter_mut()` and `saturating_add`.
//!
//! **Run:** `cargo test -p m14-exercises ex11`

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Tool,
    Food,
    Toy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub qty: u32,
    pub price_cents: u64,
    pub category: Category,
}

impl Item {
    pub fn new(name: impl Into<String>, qty: u32, price_cents: u64, category: Category) -> Self {
        Item {
            name: name.into(),
            qty,
            price_cents,
            category,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    items: Vec<Item>,
}

impl Inventory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, item: Item) {
        self.items.push(item);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Item> {
        self.items.iter()
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, Item> {
        self.items.iter_mut()
    }

    /// Lazy: nothing is allocated, and a caller that only wants `.next()` or `.count()` pays for
    /// exactly that. Returning `Vec<&Item>` would force an allocation on every caller.
    pub fn in_stock(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|i| i.qty > 0)
    }

    pub fn in_category(&self, category: Category) -> impl Iterator<Item = &Item> {
        // `move` copies `category` (it's Copy) into the closure; the closure still borrows
        // `self.items` through the iterator, which is fine: the RPIT captures `&self`'s lifetime.
        self.items.iter().filter(move |i| i.category == category)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.items.iter().map(|i| i.name.as_str())
    }

    pub fn total_value_cents(&self) -> u64 {
        self.items
            .iter()
            .map(|i| u64::from(i.qty) * i.price_cents)
            .sum()
    }

    pub fn restock_all(&mut self, n: u32) {
        for item in self.iter_mut() {
            item.qty = item.qty.saturating_add(n);
        }
    }

    /// Remove every item with `qty == 0`, returning them in their original order.
    pub fn remove_sold_out(&mut self) -> Vec<Item> {
        self.items.extract_if(.., |i| i.qty == 0).collect()
    }

    pub fn find(&self, name: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.name == name)
    }
}

impl<'a> IntoIterator for &'a Inventory {
    type Item = &'a Item;
    type IntoIter = std::slice::Iter<'a, Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<'a> IntoIterator for &'a mut Inventory {
    type Item = &'a mut Item;
    type IntoIter = std::slice::IterMut<'a, Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter_mut()
    }
}

impl IntoIterator for Inventory {
    type Item = Item;
    type IntoIter = std::vec::IntoIter<Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl FromIterator<Item> for Inventory {
    fn from_iter<I: IntoIterator<Item = Item>>(iter: I) -> Self {
        Inventory {
            items: iter.into_iter().collect(),
        }
    }
}

impl Extend<Item> for Inventory {
    fn extend<I: IntoIterator<Item = Item>>(&mut self, iter: I) {
        self.items.extend(iter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Inventory {
        [
            Item::new("hammer", 3, 1500, Category::Tool),
            Item::new("apple", 0, 50, Category::Food),
            Item::new("yo-yo", 10, 300, Category::Toy),
            Item::new("wrench", 0, 1200, Category::Tool),
        ]
        .into_iter()
        .collect()
    }

    #[test]
    fn len_iter_and_double_ended() {
        let inv = sample();
        assert_eq!(inv.len(), 4);
        assert!(!inv.is_empty());
        assert!(Inventory::new().is_empty());
        let last = inv.iter().next_back().unwrap();
        assert_eq!(last.name, "wrench");
        assert_eq!(inv.iter().len(), 4);
    }

    #[test]
    fn in_stock_is_lazy_view() {
        let inv = sample();
        let names: Vec<&str> = inv.in_stock().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["hammer", "yo-yo"]);
        assert_eq!(inv.in_stock().count(), 2);
    }

    #[test]
    fn in_category_and_names() {
        let inv = sample();
        let tools: Vec<_> = inv
            .in_category(Category::Tool)
            .map(|i| &i.name[..])
            .collect();
        assert_eq!(tools, ["hammer", "wrench"]);
        assert_eq!(inv.in_category(Category::Food).count(), 1);
        assert_eq!(
            inv.names().collect::<Vec<_>>(),
            ["hammer", "apple", "yo-yo", "wrench"]
        );
    }

    #[test]
    fn total_value_uses_u64() {
        let inv = sample();
        assert_eq!(inv.total_value_cents(), 3 * 1500 + 10 * 300);
        let big: Inventory = [Item::new("gold", u32::MAX, 1_000_000, Category::Toy)]
            .into_iter()
            .collect();
        assert_eq!(big.total_value_cents(), u64::from(u32::MAX) * 1_000_000);
    }

    #[test]
    fn restock_saturates() {
        let mut inv = sample();
        inv.add(Item::new("max", u32::MAX - 1, 1, Category::Toy));
        inv.restock_all(5);
        assert_eq!(inv.find("apple").unwrap().qty, 5);
        assert_eq!(inv.find("max").unwrap().qty, u32::MAX);
        assert!(inv.find("missing").is_none());
    }

    #[test]
    fn remove_sold_out_returns_removed_in_order() {
        let mut inv = sample();
        let gone = inv.remove_sold_out();
        assert_eq!(
            gone.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            ["apple", "wrench"]
        );
        assert_eq!(inv.names().collect::<Vec<_>>(), ["hammer", "yo-yo"]);
        assert!(inv.remove_sold_out().is_empty());
    }

    #[test]
    fn into_iterator_three_ways_and_extend() {
        let mut inv = sample();
        let mut n = 0;
        for item in &inv {
            n += item.qty;
        }
        assert_eq!(n, 13);
        for item in &mut inv {
            item.price_cents *= 2;
        }
        assert_eq!(inv.find("hammer").unwrap().price_cents, 3000);
        inv.extend([Item::new("kite", 1, 900, Category::Toy)]);
        let owned: Vec<Item> = inv.into_iter().collect();
        assert_eq!(owned.len(), 5);
        assert_eq!(owned[4].name, "kite");
    }
}
