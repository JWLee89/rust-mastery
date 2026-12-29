//! b04 fixed. Returning `v` from inside `if let Some(v) = self.map.get(key)` forces the shared
//! borrow to live until the function returns, *on every path*, including the path that then
//! calls `insert` (E0502). This is NLL "problem case #3"; the next-generation borrow checker
//! (Polonius) accepts it, stable rustc does not yet.
//!
//! The entry API does the lookup and the insert under ONE `&mut` borrow and returns
//! `&mut V` into the map: one hash computation instead of two or three.
//!
//! Trade-off: `entry` takes an owned key, so this allocates `key.to_owned()` even on a hit.
//! If hits dominate, use the two-step version below (check `contains_key` first, then
//! `insert`, then `get`), which costs an extra lookup but no allocation on hits.

use std::collections::HashMap;

pub struct Cache {
    map: HashMap<String, String>,
    loads: usize,
}

impl Cache {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            loads: 0,
        }
    }

    pub fn loads(&self) -> usize {
        self.loads
    }

    pub fn get_or_load(&mut self, key: &str) -> &String {
        let loads = &mut self.loads; // split borrow: a different field than `map`
        self.map.entry(key.to_owned()).or_insert_with(|| {
            *loads += 1;
            key.to_uppercase()
        })
    }

    /// Allocation-free on hits.
    pub fn get_or_load_no_alloc(&mut self, key: &str) -> &String {
        if !self.map.contains_key(key) {
            self.loads += 1;
            self.map.insert(key.to_owned(), key.to_uppercase());
        }
        &self.map[key]
    }
}

impl Default for Cache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn loads_once_per_key() {
        let mut c = super::Cache::new();
        assert_eq!(c.get_or_load("a"), "A");
        assert_eq!(c.get_or_load("a"), "A");
        assert_eq!(c.get_or_load_no_alloc("b"), "B");
        assert_eq!(c.get_or_load_no_alloc("b"), "B");
        assert_eq!(c.loads(), 2);
    }
}
