//! # ex04 — `Cell<T>`: mutation through `&`, with no references to the inside
//!
//! **Difficulty:** ★★
//!
//! **Goal:** learn the whole `Cell` API: `get`/`set` for `Copy` types, `replace`/`take`/`swap`
//! for any type, and `Cell::from_mut(..).as_slice_of_cells()` for aliasing-friendly slice
//! updates. Then use `Cell` for statistics inside a `&self` method.
//!
//! **Concepts:** `Cell` never hands out `&T` to its contents, so no borrow can be
//! invalidated. That is the whole soundness argument, and the reason `get` requires
//! `T: Copy`. `Cell<T>` has the same size as `T` (zero runtime overhead), and it is `!Sync`.
//!
//! **Hints:**
//! 1. `Cell::swap(&a, &b)` swaps two cells; it's fine even if `a` and `b` are the same cell.
//! 2. `take` works for `T: Default` (it is `replace(Default::default())`), so it works for
//!    `Option<String>`, which is not `Copy`.
//! 3. `apply_pairs`: `let cells = Cell::from_mut(slice).as_slice_of_cells();` then for each
//!    `(dst, src)`: `cells[dst].set(cells[dst].get() + cells[src].get())`. Aliasing `dst == src`
//!    is fine because every access is a copy.
//! 4. `Lookup::get` takes `&self` but bumps `hits`/`misses`: `self.hits.set(self.hits.get() + 1)`.
//!
//! **Run:** `cargo test -p m08-exercises ex04`

use std::cell::Cell;

/// Swaps the values in two cells.
pub fn swap_cells(a: &Cell<i32>, b: &Cell<i32>) {
    todo!()
}

/// Takes the string out of the cell, leaving `None` behind.
pub fn take_name(slot: &Cell<Option<String>>) -> Option<String> {
    todo!()
}

/// Puts `new` into the slot and returns the previous value.
pub fn replace_name(slot: &Cell<Option<String>>, new: String) -> Option<String> {
    todo!()
}

/// For each `(dst, src)` pair, in order: `slice[dst] += slice[src]`.
/// `dst == src` is allowed (doubles the element). Panics on out-of-range indices.
pub fn apply_pairs(slice: &mut [i64], pairs: &[(usize, usize)]) {
    todo!()
}

/// A read-only lookup table that records statistics even though `get` takes `&self`.
#[derive(Debug, Default)]
pub struct Lookup {
    entries: Vec<(String, i32)>,
    hits: Cell<u32>,
    misses: Cell<u32>,
}

impl Lookup {
    pub fn new(entries: Vec<(String, i32)>) -> Self {
        todo!()
    }

    /// Linear search. Increments `hits` or `misses`.
    pub fn get(&self, key: &str) -> Option<i32> {
        todo!()
    }

    pub fn stats(&self) -> (u32, u32) {
        todo!()
    }

    /// With `&mut self` you don't need `Cell` tricks: `get_mut` is a plain, checked-at-compile-time
    /// `&mut u32` to the contents.
    pub fn reset_stats(&mut self) {
        todo!()
    }
}

/// Predict the output.
///
/// ```text
/// let c = Cell::new(1);
/// let x = c.get();
/// c.set(x + 10);
/// let old = c.replace(100);
/// x + old + c.get()
/// ```
pub fn predict() -> i32 {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swap_two_cells() {
        let a = Cell::new(1);
        let b = Cell::new(2);
        swap_cells(&a, &b);
        assert_eq!((a.get(), b.get()), (2, 1));
        swap_cells(&a, &a); // same cell: must not misbehave
        assert_eq!(a.get(), 2);
    }

    #[test]
    fn take_and_replace_non_copy() {
        let slot = Cell::new(Some(String::from("ada")));
        assert_eq!(replace_name(&slot, "grace".into()), Some("ada".into()));
        assert_eq!(take_name(&slot), Some("grace".into()));
        assert_eq!(take_name(&slot), None);
    }

    #[test]
    fn apply_pairs_with_aliasing() {
        let mut v = vec![1, 2, 3];
        apply_pairs(&mut v, &[(0, 1), (2, 2), (1, 0)]);
        // v[0] = 1+2 = 3; v[2] = 3+3 = 6; v[1] = 2+3 = 5
        assert_eq!(v, [3, 5, 6]);
    }

    #[test]
    fn apply_pairs_empty() {
        let mut v: Vec<i64> = vec![];
        apply_pairs(&mut v, &[]);
        assert!(v.is_empty());
    }

    #[test]
    #[should_panic(expected = "index out of bounds")]
    fn apply_pairs_out_of_range_panics() {
        let mut v = vec![1];
        apply_pairs(&mut v, &[(0, 5)]);
    }

    #[test]
    fn lookup_counts_through_shared_ref() {
        let t = Lookup::new(vec![("a".into(), 1), ("b".into(), 2)]);
        let r1 = &t;
        let r2 = &t; // many shared refs, all able to bump the counters
        assert_eq!(r1.get("a"), Some(1));
        assert_eq!(r2.get("zzz"), None);
        assert_eq!(r1.get("b"), Some(2));
        assert_eq!(t.stats(), (2, 1));
    }

    #[test]
    fn reset_uses_get_mut() {
        let mut t = Lookup::new(vec![("a".into(), 1)]);
        t.get("a");
        t.get("x");
        t.reset_stats();
        assert_eq!(t.stats(), (0, 0));
    }

    #[test]
    fn cell_is_zero_cost_in_size() {
        assert_eq!(std::mem::size_of::<Cell<u32>>(), 4);
        assert_eq!(std::mem::size_of::<Cell<Option<String>>>(), std::mem::size_of::<Option<String>>());
    }

    #[test]
    fn prediction() {
        let c = Cell::new(1);
        let x = c.get();
        c.set(x + 10);
        let old = c.replace(100);
        assert_eq!(predict(), x + old + c.get());
    }
}
