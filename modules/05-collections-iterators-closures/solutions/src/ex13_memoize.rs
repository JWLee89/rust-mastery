//! # ex13 — Memoization: closures + HashMap
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** wrap an expensive pure function so repeated calls with the same argument are
//! served from a cache. Do it twice: as a generic struct, and as a function returning a closure.
//! Then memoize a *recursive* function (where the naive closure approach doesn't work).
//!
//! **Concepts:** generic struct holding a closure (`struct Memo<A, R, F>`), trait bounds on
//! the `impl` rather than the struct, `entry` API vs `get`-then-`insert`,
//! `Clone` bounds on keys/values, returning `impl FnMut`, recursion with an explicit cache.
//!
//! **Hints (progressive):**
//! 1. `Memo<A, R, F>` stores `f: F` and `cache: HashMap<A, R>`. `get(&mut self, a: A) -> R`.
//! 2. `if let Some(r) = self.cache.get(&a) { return r.clone(); }` then compute, insert, return.
//!    (Why not `entry(a).or_insert_with(|| (self.f)(a))`? Because the closure would need `a`
//!    after `entry` took it by value. You *can* clone `a` first — try both.)
//! 3. `memoize(f)` returns `move |a| { ... }` capturing both `f` and a `HashMap` it owns.
//! 4. A closure cannot call itself recursively. For `fib_memo`, write a helper
//!    `fn go(n: u64, cache: &mut HashMap<u64, u128>) -> u128`.
//!
//! **Run:** `cargo test -p m05-exercises ex13`

use std::collections::HashMap;
use std::hash::Hash;

/// Caches results of `f`.
// No trait bounds on the struct itself: idiomatic Rust puts bounds on the `impl` blocks that
// need them, so the type stays usable (e.g. in other generic code) without repeating bounds.
pub struct Memo<A, R, F> {
    f: F,
    cache: HashMap<A, R>,
}

impl<A, R, F> Memo<A, R, F>
where
    A: Eq + Hash + Clone,
    R: Clone,
    F: Fn(A) -> R,
{
    pub fn new(f: F) -> Self {
        Memo {
            f,
            cache: HashMap::new(),
        }
    }

    pub fn get(&mut self, a: A) -> R {
        // Two lookups on a miss (get, then insert) but zero key clones on a hit — the hot path.
        // An entry-based version clones `a` on every call: `entry(a.clone()).or_insert_with(|| f(a))`.
        if let Some(r) = self.cache.get(&a) {
            return r.clone();
        }
        let r = (self.f)(a.clone()); // parentheses: call the *field*, not a method named `f`
        self.cache.insert(a, r.clone());
        r
    }

    /// Number of cached entries.
    pub fn cached(&self) -> usize {
        self.cache.len()
    }
}

/// Return a memoized version of `f` as a closure.
pub fn memoize<A, R>(f: impl Fn(A) -> R) -> impl FnMut(A) -> R
where
    A: Eq + Hash + Clone,
    R: Clone,
{
    let mut cache: HashMap<A, R> = HashMap::new();
    // The closure owns `cache` and mutates it -> FnMut.
    move |a| {
        cache
            .entry(a.clone())
            .or_insert_with(|| f(a)) // f only runs on a miss
            .clone()
    }
}

/// n-th Fibonacci number (F(0) = 0) in O(n) using a cache. Must handle n = 150 instantly.
pub fn fib_memo(n: u64) -> u128 {
    fn go(n: u64, cache: &mut HashMap<u64, u128>) -> u128 {
        if n < 2 {
            return n as u128;
        }
        if let Some(&v) = cache.get(&n) {
            return v;
        }
        let v = go(n - 1, cache) + go(n - 2, cache);
        cache.insert(n, v);
        v
    }
    // Alternative: the bottom-up loop `(0..n).fold((0, 1), |(a, b), _| (b, a + b)).0` uses
    // O(1) memory and no hashing — usually what you'd ship. Memoization shines when the
    // subproblem graph is irregular.
    go(n, &mut HashMap::new())
}

/// Count the number of ways to climb `n` stairs taking 1, 2 or 3 steps at a time, using
/// a memo table (Vec as a dense cache — faster than HashMap when keys are 0..=n).
pub fn stair_ways(n: usize) -> u64 {
    let mut ways = vec![0u64; n + 1];
    ways[0] = 1;
    for i in 1..=n {
        // Sum the up-to-three previous entries; `saturating_sub` keeps indices >= 0.
        ways[i] = ways[i.saturating_sub(3)..i].iter().sum();
    }
    ways[n]
}

#[cfg(test)]
mod tests {
    use super::*;
    // Cell lets a `Fn` closure bump a counter through a shared reference (module 08 covers it).
    use std::cell::Cell;

    #[test]
    fn memo_struct_calls_once_per_key() {
        let calls = Cell::new(0);
        let mut m = Memo::new(|x: u64| {
            calls.set(calls.get() + 1);
            x * x
        });
        assert_eq!(m.get(4), 16);
        assert_eq!(m.get(4), 16);
        assert_eq!(m.get(5), 25);
        assert_eq!(m.get(4), 16);
        assert_eq!(calls.get(), 2);
        assert_eq!(m.cached(), 2);
    }

    #[test]
    fn memo_struct_with_string_keys() {
        let mut m = Memo::new(|s: String| s.len());
        assert_eq!(m.get("abc".to_string()), 3);
        assert_eq!(m.get("abc".to_string()), 3);
        assert_eq!(m.cached(), 1);
    }

    #[test]
    fn memoize_closure_calls_once_per_key() {
        let calls = Cell::new(0);
        let mut slow_double = memoize(|x: i32| {
            calls.set(calls.get() + 1);
            x * 2
        });
        let results: Vec<i32> = [1, 2, 1, 1, 3, 2].iter().map(|&x| slow_double(x)).collect();
        assert_eq!(results, vec![2, 4, 2, 2, 6, 4]);
        assert_eq!(calls.get(), 3);
    }

    #[test]
    fn fib_memo_values() {
        assert_eq!(fib_memo(0), 0);
        assert_eq!(fib_memo(1), 1);
        assert_eq!(fib_memo(10), 55);
        assert_eq!(fib_memo(93), 12_200_160_415_121_876_738);
        assert_eq!(fib_memo(150), 9_969_216_677_189_303_386_214_405_760_200);
    }

    #[test]
    fn stair_ways_values() {
        assert_eq!(stair_ways(0), 1);
        assert_eq!(stair_ways(1), 1);
        assert_eq!(stair_ways(2), 2);
        assert_eq!(stair_ways(3), 4);
        assert_eq!(stair_ways(4), 7);
        assert_eq!(stair_ways(10), 274);
    }
}
