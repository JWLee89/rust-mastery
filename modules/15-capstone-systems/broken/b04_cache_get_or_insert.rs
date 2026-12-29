//! b04 — get-or-load on a cache: "NLL problem case #3" (E0502)
//!
//! Task: make this compile. The logic is correct; today's borrow checker cannot prove it.
//! Run:  rustc --edition 2024 --crate-type lib broken/b04_cache_get_or_insert.rs
//!
//! Hint 1: Returning `v` from the `if let` makes the shared borrow of `self.map` last for
//!         the rest of the function body, so `insert` conflicts with it.
//! Hint 2: The entry API does lookup-or-insert with a single mutable borrow.

use std::collections::HashMap;

pub struct Cache {
    map: HashMap<String, String>,
    loads: usize,
}

impl Cache {
    pub fn get_or_load(&mut self, key: &str) -> &String {
        if let Some(v) = self.map.get(key) {
            return v;
        }
        self.loads += 1;
        self.map.insert(key.to_owned(), key.to_uppercase());
        self.map.get(key).unwrap()
    }
}
