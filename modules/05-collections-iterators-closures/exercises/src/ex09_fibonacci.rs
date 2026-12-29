//! # ex09 — Your first custom iterator: Fibonacci
//!
//! **Difficulty:** ★★
//!
//! **Goal:** implement `Iterator` for your own type, and see that you then get *every* adapter
//! (`take`, `filter`, `sum`, `zip`...) for free. Then build the same thing without a struct using
//! `std::iter::successors` and `std::iter::from_fn`.
//!
//! **Concepts:** `impl Iterator for T { type Item; fn next(&mut self) }`, iterator state in a
//! struct, ending an iterator by returning `None`, `checked_add` to stop before overflow,
//! `FusedIterator`, `iter::successors`, `iter::from_fn`, returning `impl Iterator`.
//!
//! **Spec:** yields F(0)=0, F(1)=1, F(2)=1, 2, 3, 5, ... as `u64`, and **ends** (returns `None`)
//! once the next value would overflow `u64`. Once it returns `None` it must keep returning
//! `None` (it is *fused*).
//!
//! **Hints (progressive):**
//! 1. State: the current value and the next one. Use `Option<u64>` for "next" so you can
//!    represent "the next would overflow".
//! 2. `self.next = cur.checked_add(next)`... think carefully about which value you yield.
//! 3. `successors(Some((0, 1)), |&(a, b)| ...)` produces pairs; `map(|(a, _)| a)` extracts.
//!
//! **Run:** `cargo test -p m05-exercises ex09`

use std::iter::FusedIterator;

#[derive(Debug, Clone)]
pub struct Fibonacci {
    // TODO: choose your state. Suggested: `curr: Option<u64>, next: Option<u64>`.
}

impl Fibonacci {
    pub fn new() -> Self {
        todo!()
    }
}

impl Default for Fibonacci {
    fn default() -> Self {
        Self::new()
    }
}

impl Iterator for Fibonacci {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        todo!()
    }
}

// Only true once your `next` really returns None forever after the first None.
impl FusedIterator for Fibonacci {}

/// Same sequence via `std::iter::successors`.
pub fn fib_successors() -> impl Iterator<Item = u64> {
    // `todo!()` has type `!`, which does not implement Iterator, so return a placeholder
    // iterator instead. Replace the whole body.
    std::iter::empty()
}

/// Same sequence via `std::iter::from_fn` (a closure owning mutable state).
pub fn fib_from_fn() -> impl Iterator<Item = u64> {
    std::iter::empty() // replace
}

/// Sum of the even Fibonacci numbers that are `<= limit`, written as a chain over your iterator.
pub fn sum_even_fibs_up_to(limit: u64) -> u64 {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_terms() {
        let v: Vec<u64> = Fibonacci::new().take(10).collect();
        assert_eq!(v, vec![0, 1, 1, 2, 3, 5, 8, 13, 21, 34]);
    }

    #[test]
    fn ends_before_overflow() {
        // F(0)..=F(93) fit in u64; F(94) does not.
        assert_eq!(Fibonacci::new().count(), 94);
        assert_eq!(Fibonacci::new().last(), Some(12_200_160_415_121_876_738));
    }

    #[test]
    fn is_fused() {
        let mut it = Fibonacci::new();
        for _ in 0..94 {
            assert!(it.next().is_some());
        }
        for _ in 0..5 {
            assert_eq!(it.next(), None);
        }
    }

    #[test]
    fn default_equals_new() {
        assert!(Fibonacci::default().eq(Fibonacci::new()));
    }

    #[test]
    fn successors_and_from_fn_agree() {
        assert!(fib_successors().eq(Fibonacci::new()));
        assert!(fib_from_fn().eq(Fibonacci::new()));
    }

    #[test]
    fn even_sum() {
        assert_eq!(sum_even_fibs_up_to(4_000_000), 4_613_732);
        assert_eq!(sum_even_fibs_up_to(0), 0);
        assert_eq!(sum_even_fibs_up_to(10), 10); // 0 + 2 + 8
    }

    #[test]
    fn adapters_for_free() {
        let pairs: Vec<(u64, u64)> = Fibonacci::new().zip(Fibonacci::new().skip(1)).take(3).collect();
        assert_eq!(pairs, vec![(0, 1), (1, 1), (1, 2)]);
    }
}
