//! b08 — a getter borrows ALL of self, not one field (E0502)
//!
//! Task: make `tick` compile. Keep the behaviour.
//! Run:  rustc --edition 2024 --crate-type lib broken/b08_getter_borrows_all.rs
//!
//! Hint 1: Inside the type's own methods you can borrow fields directly: `&self.a` and `&mut self.b` are disjoint.
//! Hint 2: A method call `self.items()` borrows the whole `self` for as long as its result lives.

pub struct World {
    items: Vec<u32>,
    log: Vec<String>,
}

impl World {
    fn items(&self) -> &[u32] {
        &self.items
    }
    fn log_mut(&mut self) -> &mut Vec<String> {
        &mut self.log
    }
    pub fn tick(&mut self) {
        for item in self.items() {
            self.log_mut().push(format!("saw {item}"));
        }
    }
}
