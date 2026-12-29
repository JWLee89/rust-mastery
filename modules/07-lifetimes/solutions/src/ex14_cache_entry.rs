//! # ex14 — a cache that returns references (entry API)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** implement `get_or_insert_with(&mut self, k, f) -> &V` and friends. The naive
//! "look up, return if found, else insert" version hits NLL problem case #3
//! (`broken/b09_nll_problem_case_3.rs`). The entry API does one hash lookup and sidesteps it.
//!
//! **Concepts:** `HashMap::entry`, `Entry::{Occupied, Vacant}`, `OccupiedEntry::into_mut`
//! (returns `&'map mut V`, unlike `get_mut` which is tied to the entry), `or_default`,
//! downgrading `&mut V` to `&V`, maps whose keys borrow from input text, memoization.
//!
//! **Hints:**
//! 1. `match self.map.entry(key) { Entry::Occupied(e) => .., Entry::Vacant(e) => .. }` —
//!    inside the arms you may still touch `self.hits` / `self.misses`: disjoint fields.
//! 2. `e.into_mut()` / `e.insert(v)` both return `&'map mut V`.
//! 3. `word_positions` keys are `&'t str` slices of the input — no `String` allocation per word.
//! 4. `memo_fib`: you cannot hold an `Entry` (a `&mut` into the map) across the recursive calls
//!    that also need `&mut memo`. Look up -> compute -> insert.
//!
//! **Run:** `cargo test -p m07-exercises ex14`

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::Hash;

#[derive(Debug)]
pub struct Cache<K, V> {
    map: HashMap<K, V>,
    hits: u64,
    misses: u64,
}

impl<K, V> Default for Cache<K, V> {
    fn default() -> Self {
        Cache {
            map: HashMap::new(),
            hits: 0,
            misses: 0,
        }
    }
}

impl<K: Hash + Eq, V> Cache<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the cached value, computing it with `f` on a miss. `f` runs at most once.
    pub fn get_or_insert_with<F: FnOnce() -> V>(&mut self, key: K, f: F) -> &V {
        // One hash + probe. `self.map` is borrowed mutably by the entry; `self.hits` and
        // `self.misses` are different fields, so updating them is fine (split borrow).
        match self.map.entry(key) {
            Entry::Occupied(e) => {
                self.hits += 1;
                e.into_mut() // &'self mut V, coerced to &V
            }
            Entry::Vacant(e) => {
                self.misses += 1;
                e.insert(f())
            }
        }
    }

    /// Like `get_or_insert_with` but the computation may fail; failures are NOT cached.
    pub fn get_or_try_insert_with<E, F>(&mut self, key: K, f: F) -> Result<&V, E>
    where
        F: FnOnce() -> Result<V, E>,
    {
        match self.map.entry(key) {
            Entry::Occupied(e) => {
                self.hits += 1;
                Ok(e.into_mut())
            }
            Entry::Vacant(e) => {
                self.misses += 1;
                Ok(e.insert(f()?))
            }
        }
    }

    /// Mutable access, inserting `V::default()` if absent (does not touch hit/miss counters).
    pub fn get_mut_or_default(&mut self, key: K) -> &mut V
    where
        V: Default,
    {
        self.map.entry(key).or_default()
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }

    pub fn misses(&self) -> u64 {
        self.misses
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// Map each whitespace-separated word to the list of its 0-based word positions.
/// Keys borrow from `text`: the map is only valid while `text` is.
pub fn word_positions(text: &str) -> HashMap<&str, Vec<usize>> {
    let mut map: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, w) in text.split_whitespace().enumerate() {
        map.entry(w).or_default().push(i);
    }
    map
}

/// Fibonacci with memoization (fib(0)=0, fib(1)=1). Valid up to n = 93 for u64.
pub fn memo_fib(n: u64, memo: &mut HashMap<u64, u64>) -> u64 {
    if n < 2 {
        return n;
    }
    if let Some(&v) = memo.get(&n) {
        return v; // returning a COPY, not a borrow: no NLL case #3 issue here
    }
    let v = memo_fib(n - 1, memo) + memo_fib(n - 2, memo);
    memo.insert(n, v);
    v
}

// Alternative approaches:
// - When K = String and you only have a `&str`, `entry` forces an allocation even on hits.
//   Common workaround: `if let Some(v) = map.get(k) {..}` (copy/clone out) else insert with
//   `k.to_owned()` — two lookups on a miss, zero allocations on a hit. (The `raw_entry` API that
//   solved this is unstable in std; `hashbrown` offers `entry_ref`.)

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn computes_once_and_counts() {
        let calls = Cell::new(0);
        let mut c = Cache::new();
        let compute = || {
            calls.set(calls.get() + 1);
            "expensive".to_string()
        };
        assert_eq!(c.get_or_insert_with(1, compute), "expensive");
        assert_eq!(
            c.get_or_insert_with(1, || unreachable!("cached")),
            "expensive"
        );
        assert_eq!(calls.get(), 1);
        assert_eq!((c.hits(), c.misses()), (1, 1));
        assert_eq!(c.len(), 1);
    }

    #[test]
    fn distinct_keys_miss() {
        let mut c = Cache::new();
        for k in ["a", "b", "a", "c", "b"] {
            c.get_or_insert_with(k, || k.len());
        }
        assert_eq!((c.hits(), c.misses()), (2, 3));
        assert!(!c.is_empty());
    }

    #[test]
    fn try_insert_does_not_cache_errors() {
        let mut c: Cache<u8, u32> = Cache::new();
        let r: Result<&u32, &str> = c.get_or_try_insert_with(1, || Err("boom"));
        assert_eq!(r, Err("boom"));
        assert!(c.is_empty());
        assert_eq!(c.get_or_try_insert_with::<&str, _>(1, || Ok(5)), Ok(&5));
        assert_eq!(
            c.get_or_try_insert_with::<&str, _>(1, || Err("unused")),
            Ok(&5)
        );
        assert_eq!((c.hits(), c.misses()), (1, 2));
    }

    #[test]
    fn get_mut_or_default_accumulates() {
        let mut c: Cache<&str, Vec<i32>> = Cache::new();
        c.get_mut_or_default("x").push(1);
        c.get_mut_or_default("x").push(2);
        assert_eq!(c.get_or_insert_with("x", Vec::new), &vec![1, 2]);
    }

    #[test]
    fn word_positions_borrowed_keys() {
        let text = String::from("the cat and the hat and the bat");
        let m = word_positions(&text);
        assert_eq!(m["the"], [0, 3, 6]);
        assert_eq!(m["and"], [2, 5]);
        assert_eq!(m["bat"], [7]);
        assert_eq!(m.len(), 5);
        assert!(word_positions("   ").is_empty());
    }

    #[test]
    fn fib_values_and_memo_growth() {
        let mut memo = HashMap::new();
        assert_eq!(memo_fib(0, &mut memo), 0);
        assert_eq!(memo_fib(1, &mut memo), 1);
        assert_eq!(memo_fib(10, &mut memo), 55);
        assert_eq!(memo_fib(90, &mut memo), 2_880_067_194_370_816_120);
        assert_eq!(memo.len(), 89, "entries for 2..=90");
    }
}
