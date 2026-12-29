//! b13 — E0502: method borrows all of `self`, but you only needed one field
//! Make it compile WITHOUT cloning `self.items`.
//! Run: rustc --edition 2024 --crate-type lib broken/b13_self_method_conflict.rs
//! Hint: borrow disjoint fields directly instead of through `&self` methods.

pub struct Report {
    pub items: Vec<u32>,
    pub total: u64,
}

impl Report {
    fn items(&self) -> &[u32] {
        &self.items
    }
    fn add(&mut self, x: u32) {
        self.total += u64::from(x);
    }
    pub fn recompute(&mut self) {
        self.total = 0;
        for &x in self.items() {
            self.add(x);
        }
    }
}
