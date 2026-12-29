//! # ex03 — `Rc<Cell<T>>`: a shared counter, and reading refcounts
//!
//! **Difficulty:** ★
//!
//! **Goal:** several independent "clickers" share one counter. Each clicker owns an
//! `Rc<Cell<u64>>`. `Rc` gives shared ownership; `Cell` gives mutation through a shared
//! reference. Then predict `Rc::strong_count` at several points.
//!
//! **Concepts:** `Rc::new`, `Rc::clone(&rc)` (the explicit spelling is idiomatic: it signals
//! "cheap refcount bump, not a deep copy"), `Rc::strong_count`, `Rc::ptr_eq`, `Cell::get`/`set`,
//! `Rc` drop decrementing the count.
//!
//! **Hints:**
//! 1. `Counter::new` creates `Rc::new(Cell::new(0))`.
//! 2. `Counter::clicker` returns `Clicker { count: Rc::clone(&self.count), step }`.
//! 3. `click` is `self.count.set(self.count.get() + self.step)`. Note it takes `&self`!
//! 4. For the prediction function, count how many `Rc`s are alive at each line.
//!
//! **Run:** `cargo test -p m08-exercises ex03`

use std::cell::Cell;
use std::rc::Rc;

/// The owner of the shared count.
#[derive(Debug)]
pub struct Counter {
    count: Rc<Cell<u64>>,
}

/// A handle that adds `step` to the shared count on each click.
#[derive(Debug, Clone)]
pub struct Clicker {
    count: Rc<Cell<u64>>,
    step: u64,
}

impl Counter {
    pub fn new() -> Self {
        Counter { count: Rc::new(Cell::new(0)) }
    }

    /// Creates a clicker that shares this counter.
    pub fn clicker(&self, step: u64) -> Clicker {
        // `Rc::clone(&x)` rather than `x.clone()`: same code, but readers instantly see that
        // this is a refcount increment (non-atomic `+= 1`), not a copy of the data.
        Clicker { count: Rc::clone(&self.count), step }
    }

    pub fn value(&self) -> u64 {
        self.count.get()
    }

    /// How many handles (the counter itself plus live clickers) share the count.
    pub fn handles(&self) -> usize {
        Rc::strong_count(&self.count)
    }

    pub fn reset(&self) {
        // `&self`, yet we mutate: that is exactly what `Cell` is for.
        self.count.set(0);
    }
}

impl Default for Counter {
    fn default() -> Self {
        Self::new()
    }
}

impl Clicker {
    /// Adds `step` to the shared count. Note: `&self`, not `&mut self`.
    pub fn click(&self) {
        // `Cell<u64>`: copy the value out, compute, copy it back in. No references to the
        // inside are ever created, which is why this is sound without any runtime check.
        self.count.set(self.count.get() + self.step);
    }

    /// True if both clickers point at the same counter allocation.
    pub fn same_counter(&self, other: &Clicker) -> bool {
        // Compare addresses, not values: two separate counters at 0 are still different.
        Rc::ptr_eq(&self.count, &other.count)
    }
}

/// Predict the output. Return the four strong counts, in order, that this code prints:
///
/// ```text
/// let a = Rc::new(5);                // (1)
/// let b = Rc::clone(&a);             // (2) after this line
/// { let c = Rc::clone(&b); }         // (3) after this block
/// let d = a;                         // (4) after this line (a moved into d)
/// ```
pub fn predict_counts() -> [usize; 4] {
    // (1) 1   (2) 2   (3) back to 2: `c` dropped at `}`
    // (4) still 2: a move transfers the existing Rc, no clone, no increment.
    [1, 2, 2, 2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clickers_share_one_count() {
        let c = Counter::new();
        let a = c.clicker(1);
        let b = c.clicker(10);
        a.click();
        b.click();
        a.click();
        assert_eq!(c.value(), 12);
    }

    #[test]
    fn handles_tracks_live_clickers() {
        let c = Counter::new();
        assert_eq!(c.handles(), 1);
        let a = c.clicker(1);
        let b = a.clone();
        assert_eq!(c.handles(), 3);
        drop(a);
        assert_eq!(c.handles(), 2);
        drop(b);
        assert_eq!(c.handles(), 1);
    }

    #[test]
    fn clicker_outlives_counter() {
        let k = {
            let c = Counter::new();
            c.clicker(2)
        };
        // The counter struct is gone, but the allocation lives on through `k`.
        k.click();
        k.click();
        assert_eq!(k.count.get(), 4);
        assert_eq!(Rc::strong_count(&k.count), 1);
    }

    #[test]
    fn reset_through_shared_ref() {
        let c = Counter::default();
        let a = c.clicker(5);
        a.click();
        c.reset();
        a.click();
        assert_eq!(c.value(), 5);
    }

    #[test]
    fn ptr_eq_distinguishes_counters() {
        let c1 = Counter::new();
        let c2 = Counter::new();
        let a = c1.clicker(1);
        assert!(a.same_counter(&c1.clicker(3)));
        assert!(!a.same_counter(&c2.clicker(1)));
    }

    #[test]
    fn prediction() {
        let a = Rc::new(5);
        let mut seen = [Rc::strong_count(&a), 0, 0, 0];
        let b = Rc::clone(&a);
        seen[1] = Rc::strong_count(&b);
        {
            let _c = Rc::clone(&b);
        }
        seen[2] = Rc::strong_count(&b);
        let d = a;
        seen[3] = Rc::strong_count(&d);
        assert_eq!(predict_counts(), seen);
    }
}
