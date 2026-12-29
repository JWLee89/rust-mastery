//! # Exercise 06 — Inventory with `Option` (★★)
//!
//! **Goal:** a small inventory where many things are *optionally* present: an
//! item may be missing, its price may be unknown, its supplier may be unset.
//! Practice returning `Option<&T>` / `Option<&mut T>` and chaining with
//! combinators instead of nested `match`es.
//!
//! **Concepts:** `Option<&T>` vs `&Option<T>`, `as_deref`, `and_then`, `map`,
//! `is_some_and`, `Option::replace`, `?` on `Option`, `Vec::swap_remove` vs
//! `remove`, `std::mem::replace`.
//!
//! **Hints (progressive):**
//! 1. Write `get` with a `for` loop or `self.items.iter().find(|i| i.name == name)`.
//! 2. `get_mut` is the same with `iter_mut()`.
//! 3. `supplier_of`: `self.get(name)?.supplier.as_deref()` turns
//!    `&Option<String>` into `Option<&str>`.
//! 4. `value_of`: `let item = self.get(name)?; let price = item.price_cents?;`
//! 5. `set_price` returns `None` if the item doesn't exist, otherwise
//!    `Some(old_price)` (which itself may be `None`): `Option<Option<u32>>`.
//!    `Option::replace` / `std::mem::replace` return the old value.
//!
//! **Run:** `cargo test -p m03-exercises ex06`

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub qty: u32,
    pub price_cents: Option<u32>,
    pub supplier: Option<String>,
}

impl Item {
    /// Convenience constructor for tests: priced, no supplier.
    pub fn new(name: &str, qty: u32, price_cents: Option<u32>) -> Self {
        Self {
            name: name.to_string(),
            qty,
            price_cents,
            supplier: None,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Inventory {
    items: Vec<Item>,
}

impl Inventory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Insert or replace (by name). Returns the replaced item, like `HashMap::insert`.
    pub fn add(&mut self, item: Item) -> Option<Item> {
        match self.get_mut(&item.name) {
            // mem::replace swaps the new value in and hands back the old one:
            // no clone, no temporary "hole".
            Some(slot) => Some(std::mem::replace(slot, item)),
            None => {
                self.items.push(item);
                None
            }
        }
    }

    pub fn get(&self, name: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.name == name)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.name == name)
    }

    /// `None` if the item is missing *or* unpriced.
    pub fn price_of(&self, name: &str) -> Option<u32> {
        // and_then flattens Option<Option<u32>> into Option<u32>.
        self.get(name).and_then(|i| i.price_cents)
    }

    pub fn supplier_of(&self, name: &str) -> Option<&str> {
        // ? on Option: return None early if the item is missing.
        // as_deref: &Option<String> -> Option<&str>, borrowing (no clone).
        self.get(name)?.supplier.as_deref()
    }

    /// Exists and qty > 0.
    pub fn in_stock(&self, name: &str) -> bool {
        self.get(name).is_some_and(|i| i.qty > 0)
    }

    /// qty * price as u64 (cannot overflow: u32 * u32 fits in u64).
    pub fn value_of(&self, name: &str) -> Option<u64> {
        let item = self.get(name)?;
        let price = item.price_cents?;
        Some(u64::from(item.qty) * u64::from(price))
    }

    /// Sum of qty * price over priced items. Unpriced items count as 0.
    pub fn total_value(&self) -> u64 {
        let mut total = 0u64;
        for item in &self.items {
            // if-let: we only care about the Some case.
            if let Some(price) = item.price_cents {
                total += u64::from(item.qty) * u64::from(price);
            }
        }
        total
    }

    /// Take one unit. Returns the remaining qty, or `None` if missing / out of stock.
    pub fn take_one(&mut self, name: &str) -> Option<u32> {
        let item = self.get_mut(name)?;
        // checked_sub returns None at 0: exactly our "out of stock" case.
        item.qty = item.qty.checked_sub(1)?;
        Some(item.qty)
    }

    /// Remove by name, preserving the order of the remaining items.
    pub fn remove(&mut self, name: &str) -> Option<Item> {
        let idx = self.items.iter().position(|i| i.name == name)?;
        // `remove` is O(n) but keeps order; `swap_remove` is O(1) but
        // reorders. Our tests require order, so `remove`.
        Some(self.items.remove(idx))
    }

    /// Set (or clear) the price. Returns `None` if the item doesn't exist,
    /// else `Some(previous_price)`.
    pub fn set_price(&mut self, name: &str, price: Option<u32>) -> Option<Option<u32>> {
        let item = self.get_mut(name)?;
        Some(std::mem::replace(&mut item.price_cents, price))
    }

    /// Cheapest *priced* item; ties keep the first. `None` if nothing is priced.
    pub fn cheapest(&self) -> Option<&Item> {
        let mut best: Option<(&Item, u32)> = None;
        for item in &self.items {
            // let-else skips unpriced items.
            let Some(price) = item.price_cents else {
                continue;
            };
            if best.is_none_or(|(_, p)| price < p) {
                best = Some((item, price));
            }
        }
        best.map(|(item, _)| item)
    }

    /// Names in insertion order.
    pub fn names(&self) -> Vec<&str> {
        self.items.iter().map(|i| i.name.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Inventory {
        let mut inv = Inventory::new();
        inv.add(Item::new("apple", 10, Some(50)));
        inv.add(Item::new("pear", 0, Some(80)));
        inv.add(Item {
            supplier: Some("Acme".into()),
            ..Item::new("mystery", 3, None)
        });
        inv
    }

    #[test]
    fn new_is_empty() {
        let inv = Inventory::new();
        assert!(inv.is_empty());
        assert_eq!(inv.len(), 0);
        assert_eq!(inv, Inventory::default());
    }

    #[test]
    fn add_inserts_then_replaces() {
        let mut inv = sample();
        assert_eq!(inv.len(), 3);
        let old = inv.add(Item::new("apple", 1, Some(60)));
        assert_eq!(old, Some(Item::new("apple", 10, Some(50))));
        assert_eq!(inv.len(), 3);
        assert_eq!(inv.get("apple").map(|i| i.qty), Some(1));
        assert_eq!(inv.names(), vec!["apple", "pear", "mystery"], "replace keeps position");
    }

    #[test]
    fn get_and_get_mut() {
        let mut inv = sample();
        assert!(inv.get("banana").is_none());
        if let Some(item) = inv.get_mut("pear") {
            item.qty += 5;
        }
        assert_eq!(inv.get("pear").unwrap().qty, 5);
        assert!(inv.get_mut("banana").is_none());
    }

    #[test]
    fn price_of_missing_vs_unpriced() {
        let inv = sample();
        assert_eq!(inv.price_of("apple"), Some(50));
        assert_eq!(inv.price_of("mystery"), None);
        assert_eq!(inv.price_of("banana"), None);
    }

    #[test]
    fn supplier_as_str() {
        let inv = sample();
        assert_eq!(inv.supplier_of("mystery"), Some("Acme"));
        assert_eq!(inv.supplier_of("apple"), None);
        assert_eq!(inv.supplier_of("nope"), None);
    }

    #[test]
    fn in_stock_checks() {
        let inv = sample();
        assert!(inv.in_stock("apple"));
        assert!(!inv.in_stock("pear"), "qty 0");
        assert!(!inv.in_stock("banana"), "missing");
    }

    #[test]
    fn values() {
        let inv = sample();
        assert_eq!(inv.value_of("apple"), Some(500));
        assert_eq!(inv.value_of("pear"), Some(0));
        assert_eq!(inv.value_of("mystery"), None);
        assert_eq!(inv.value_of("banana"), None);
        assert_eq!(inv.total_value(), 500);
    }

    #[test]
    fn value_does_not_overflow() {
        let mut inv = Inventory::new();
        inv.add(Item::new("gold", u32::MAX, Some(u32::MAX)));
        assert_eq!(
            inv.value_of("gold"),
            Some(u64::from(u32::MAX) * u64::from(u32::MAX))
        );
        assert_eq!(inv.total_value(), u64::from(u32::MAX) * u64::from(u32::MAX));
    }

    #[test]
    fn take_one_until_empty() {
        let mut inv = Inventory::new();
        inv.add(Item::new("x", 2, None));
        assert_eq!(inv.take_one("x"), Some(1));
        assert_eq!(inv.take_one("x"), Some(0));
        assert_eq!(inv.take_one("x"), None);
        assert_eq!(inv.get("x").unwrap().qty, 0, "stays at 0");
        assert_eq!(inv.take_one("missing"), None);
    }

    #[test]
    fn remove_preserves_order() {
        let mut inv = sample();
        let removed = inv.remove("apple").unwrap();
        assert_eq!(removed.name, "apple");
        assert_eq!(inv.names(), vec!["pear", "mystery"]);
        assert_eq!(inv.remove("apple"), None);
    }

    #[test]
    fn set_price_returns_nested_option() {
        let mut inv = sample();
        assert_eq!(inv.set_price("apple", Some(55)), Some(Some(50)));
        assert_eq!(inv.price_of("apple"), Some(55));
        assert_eq!(inv.set_price("mystery", Some(1)), Some(None));
        assert_eq!(inv.set_price("apple", None), Some(Some(55)));
        assert_eq!(inv.price_of("apple"), None);
        assert_eq!(inv.set_price("banana", Some(1)), None);
    }

    #[test]
    fn cheapest_ignores_unpriced_and_keeps_first_tie() {
        let mut inv = sample();
        assert_eq!(inv.cheapest().map(|i| i.name.as_str()), Some("apple"));
        inv.add(Item::new("plum", 1, Some(50)));
        assert_eq!(inv.cheapest().map(|i| i.name.as_str()), Some("apple"));
        inv.add(Item::new("fig", 1, Some(5)));
        assert_eq!(inv.cheapest().map(|i| i.name.as_str()), Some("fig"));

        let mut only_unpriced = Inventory::new();
        only_unpriced.add(Item::new("a", 1, None));
        assert_eq!(only_unpriced.cheapest(), None);
        assert_eq!(Inventory::new().cheapest(), None);
    }
}
