//! # ex06 — split borrows: disjoint fields and disjoint slice elements
//!
//! **Difficulty:** ★★
//!
//! **Goal:** mutate one part of a value while reading/mutating another part — the borrow checker
//! allows this when it can SEE the parts are disjoint (distinct struct fields, or slices produced
//! by `split_at_mut` / `split_first_mut` / `get_disjoint_mut`). It does NOT reason about indices
//! or about what a method body touches.
//!
//! **Concepts:** field-level borrows, why getters borrow all of `self`, returning several `&mut`
//! from one `&mut self`, `split_at_mut`, `split_first_mut`, `get_disjoint_mut` (stable since 1.86).
//!
//! **Hints:**
//! 1. In `restock_low`, iterate `self.items.iter_mut()` and push into `self.log` — two different
//!    fields, so two different borrows. Calling `self.log_line(..)` (a `&mut self` method) inside
//!    the loop would NOT compile.
//! 2. `parts_mut` is a one-liner: `(&mut self.items, &mut self.log)`.
//! 3. `transfer`: `balances.get_disjoint_mut([from, to])` returns `Result<[&mut T; 2], _>` and
//!    errors on overlap or out-of-bounds.
//! 4. `add_first_to_rest`: `split_first_mut()` -> `Option<(&mut T, &mut [T])>`.
//!
//! **Run:** `cargo test -p m07-exercises ex06`

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub qty: u32,
}

#[derive(Debug, Default)]
pub struct Inventory {
    pub items: Vec<Item>,
    pub log: Vec<String>,
    pub restocks: u32,
}

impl Inventory {
    /// For each item with `qty < threshold`: add `amount`, push `"restocked {name} to {qty}"`
    /// into `log`, and increment `restocks`.
    pub fn restock_low(&mut self, threshold: u32, amount: u32) {
        // Three disjoint field borrows: `&mut self.items` (via iter_mut), `&mut self.log`,
        // `&mut self.restocks`. Fine — the compiler tracks borrows per field PATH.
        for item in self.items.iter_mut().filter(|i| i.qty < threshold) {
            item.qty += amount;
            self.log
                .push(format!("restocked {} to {}", item.name, item.qty));
            self.restocks += 1;
        }
    }

    /// Hand out two simultaneous mutable views. Callers can then mutate both at once — this is
    /// the standard way to "export" a split borrow across a method boundary.
    pub fn parts_mut(&mut self) -> (&mut [Item], &mut Vec<String>) {
        (&mut self.items, &mut self.log)
    }
}

/// Move `amount` from `balances[from]` to `balances[to]`. Returns `false` (and changes nothing)
/// if `from == to`, an index is out of bounds, or the source balance is insufficient.
pub fn transfer(balances: &mut [i64], from: usize, to: usize, amount: i64) -> bool {
    // `get_disjoint_mut` checks bounds AND non-overlap at runtime, then hands out two `&mut`.
    let Ok([src, dst]) = balances.get_disjoint_mut([from, to]) else {
        return false;
    };
    if *src < amount {
        return false;
    }
    *src -= amount;
    *dst += amount;
    true
}

/// Add the first element to every other element. No-op on empty input.
pub fn add_first_to_rest(v: &mut [i32]) {
    if let Some((first, rest)) = v.split_first_mut() {
        // `first` is `&mut i32` but we only read it; copying it out (`let f = *first;`) would
        // also be fine and is what LLVM ends up doing anyway.
        for x in rest {
            *x += *first;
        }
    }
}

/// Swap the two halves' corresponding elements: `v[i] <-> v[mid + i]` for `i < mid`,
/// where `mid = v.len() / 2`. For odd lengths the last element stays put.
pub fn swap_halves<T>(v: &mut [T]) {
    let mid = v.len() / 2;
    let (left, right) = v.split_at_mut(mid);
    // zip stops at the shorter side, so for odd lengths right's last element is untouched.
    for (a, b) in left.iter_mut().zip(right.iter_mut()) {
        std::mem::swap(a, b);
    }
}

// Alternative approaches:
// - `transfer` with `split_at_mut`: order the indices, split at the larger one, and index each
//   half. More code, same safety; `get_disjoint_mut` is the modern idiom.
// - `swap_halves` could call `v.swap(i, mid + i)` in a loop (index-based, also fine).

#[cfg(test)]
mod tests {
    use super::*;

    fn inv() -> Inventory {
        Inventory {
            items: vec![
                Item {
                    name: "bolt".into(),
                    qty: 3,
                },
                Item {
                    name: "nut".into(),
                    qty: 50,
                },
                Item {
                    name: "gear".into(),
                    qty: 0,
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn restock_only_low_items() {
        let mut i = inv();
        i.restock_low(10, 20);
        assert_eq!(i.items[0].qty, 23);
        assert_eq!(i.items[1].qty, 50);
        assert_eq!(i.items[2].qty, 20);
        assert_eq!(i.log, ["restocked bolt to 23", "restocked gear to 20"]);
        assert_eq!(i.restocks, 2);
    }

    #[test]
    fn restock_nothing_when_all_high() {
        let mut i = inv();
        i.restock_low(0, 5);
        assert!(i.log.is_empty());
        assert_eq!(i.restocks, 0);
    }

    #[test]
    fn parts_mut_gives_two_live_mut_borrows() {
        let mut i = inv();
        let (items, log) = i.parts_mut();
        for it in items.iter_mut() {
            it.qty *= 2;
            log.push(it.name.clone());
        }
        assert_eq!(i.items[0].qty, 6);
        assert_eq!(i.log, ["bolt", "nut", "gear"]);
    }

    #[test]
    fn transfer_both_directions() {
        let mut b = [100, 0, 50];
        assert!(transfer(&mut b, 0, 1, 30));
        assert_eq!(b, [70, 30, 50]);
        assert!(transfer(&mut b, 2, 0, 50));
        assert_eq!(b, [120, 30, 0]);
    }

    #[test]
    fn transfer_rejects_bad_requests() {
        let mut b = [10, 10];
        assert!(!transfer(&mut b, 0, 0, 1), "same index");
        assert!(!transfer(&mut b, 0, 5, 1), "out of bounds");
        assert!(!transfer(&mut b, 0, 1, 11), "insufficient funds");
        assert_eq!(b, [10, 10]);
        assert!(transfer(&mut b, 0, 1, 10), "exact balance is allowed");
        assert_eq!(b, [0, 20]);
    }

    #[test]
    fn add_first_cases() {
        let mut v = [5, 1, 2, 3];
        add_first_to_rest(&mut v);
        assert_eq!(v, [5, 6, 7, 8]);
        let mut e: [i32; 0] = [];
        add_first_to_rest(&mut e);
        let mut one = [9];
        add_first_to_rest(&mut one);
        assert_eq!(one, [9]);
    }

    #[test]
    fn swap_halves_even_odd_empty() {
        let mut v = [1, 2, 3, 4];
        swap_halves(&mut v);
        assert_eq!(v, [3, 4, 1, 2]);
        let mut w = vec!["a", "b", "c", "d", "e"];
        swap_halves(&mut w);
        assert_eq!(w, ["c", "d", "a", "b", "e"]);
        let mut e: Vec<String> = vec![];
        swap_halves(&mut e);
        assert!(e.is_empty());
    }
}
