//! # ex13 — A bitset: 64 set members per machine word
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** a `HashSet<usize>` spends ~16+ bytes per member plus hashing. When members are
//! small dense integers (node ids, grid cells, "visited" flags, AoC valve masks), a bitset spends
//! **one bit**, and set operations become word-wide `|`, `&`, `& !` that process 64 members per
//! instruction (more with SIMD). Implement a growable bitset with fast iteration over members.
//!
//! ```text
//! members {1, 3, 64, 66}
//! words[0] = ...0000_1010   bit i of word w  <=>  member w * 64 + i
//! words[1] = ...0000_0101
//! ```
//!
//! **Concepts:** `i / 64` and `i % 64` (compiled to `>> 6` and `& 63`), `1u64 << bit`,
//! `count_ones` (one `cnt`/`popcnt` instruction), `trailing_zeros`, clearing the lowest set bit
//! with `w & (w - 1)`, zipping word slices for set algebra, returning `impl Iterator + '_`.
//!
//! **Hints (progressive):**
//! 1. `insert`: if `i / 64 >= words.len()`, `resize(i / 64 + 1, 0)` first. Return whether the bit
//!    was newly set (like `HashSet::insert`).
//! 2. `contains`/`remove` on an index past the end: `false`, no growth (`words.get(w)`).
//! 3. `union_with`: grow `self` to `other`'s length, then `for (a, b) in zip { *a |= b }`.
//!    `intersect_with`: `&=` over the common prefix and zero the rest of `self`.
//! 4. `iter`: `flat_map` over `(word_index, word)`; for each word, loop: `tz = w.trailing_zeros()`,
//!    yield `wi * 64 + tz`, `w &= w - 1`. `std::iter::from_fn` is handy.
//!
//! **Run:** `cargo test -p m13-exercises ex13`

/// A growable set of `usize` backed by `Vec<u64>`.
#[derive(Debug, Clone, Default)]
pub struct BitSet {
    words: Vec<u64>,
}

impl BitSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// Pre-allocate room for members `0..n` (avoids regrowth during inserts).
    pub fn with_capacity(n: usize) -> Self {
        Self {
            words: vec![0; n.div_ceil(64)],
        }
    }

    /// Add `i`. Returns `true` if it was not already present.
    pub fn insert(&mut self, i: usize) -> bool {
        let (w, bit) = (i / 64, i % 64);
        if w >= self.words.len() {
            self.words.resize(w + 1, 0);
        }
        let mask = 1u64 << bit;
        let was_absent = self.words[w] & mask == 0;
        self.words[w] |= mask;
        was_absent
    }

    /// Remove `i`. Returns `true` if it was present.
    pub fn remove(&mut self, i: usize) -> bool {
        let mask = 1u64 << (i % 64);
        match self.words.get_mut(i / 64) {
            Some(word) => {
                let was_present = *word & mask != 0;
                *word &= !mask;
                was_present
            }
            None => false,
        }
    }

    pub fn contains(&self, i: usize) -> bool {
        self.words
            .get(i / 64)
            .is_some_and(|&word| word & (1u64 << (i % 64)) != 0)
    }

    /// Number of members: one popcount per word.
    pub fn len(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.words.iter().all(|&w| w == 0)
    }

    /// `self = self ∪ other`.
    pub fn union_with(&mut self, other: &BitSet) {
        if self.words.len() < other.words.len() {
            self.words.resize(other.words.len(), 0);
        }
        // zip: no bounds checks, and the loop vectorizes (2 words per NEON op).
        for (a, b) in self.words.iter_mut().zip(&other.words) {
            *a |= b;
        }
    }

    /// `self = self ∩ other`.
    pub fn intersect_with(&mut self, other: &BitSet) {
        let common = self.words.len().min(other.words.len());
        for (a, b) in self.words.iter_mut().zip(&other.words) {
            *a &= b;
        }
        // Members of self beyond other's length cannot be in the intersection.
        self.words[common..].fill(0);
    }

    /// `self = self \ other`.
    pub fn difference_with(&mut self, other: &BitSet) {
        for (a, b) in self.words.iter_mut().zip(&other.words) {
            *a &= !b;
        }
    }

    /// True if every member of `self` is in `other`.
    pub fn is_subset(&self, other: &BitSet) -> bool {
        self.words.iter().enumerate().all(|(i, &a)| {
            let b = other.words.get(i).copied().unwrap_or(0);
            a & !b == 0
        })
    }

    /// Members in increasing order.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.words.iter().enumerate().flat_map(|(wi, &word)| {
            let mut w = word;
            std::iter::from_fn(move || {
                if w == 0 {
                    return None;
                }
                let tz = w.trailing_zeros() as usize; // one `rbit`+`clz` / `tzcnt` instruction
                w &= w - 1; // clear the lowest set bit
                Some(wi * 64 + tz)
            })
        })
    }
}

impl PartialEq for BitSet {
    /// Sets are equal if they have the same members, regardless of trailing zero words.
    fn eq(&self, other: &Self) -> bool {
        let n = self.words.len().max(other.words.len());
        (0..n).all(|i| {
            self.words.get(i).copied().unwrap_or(0) == other.words.get(i).copied().unwrap_or(0)
        })
    }
}

impl Eq for BitSet {}

impl FromIterator<usize> for BitSet {
    fn from_iter<I: IntoIterator<Item = usize>>(iter: I) -> Self {
        let mut s = BitSet::new();
        for i in iter {
            s.insert(i);
        }
        s
    }
}

// Alternative approaches:
// - Fixed universe ≤ 64 or ≤ 128 (AoC "which valves are open"): a bare `u64`/`u128` *is* the
//   set, it is `Copy`, hashable, and fits in a register — perfect as a memo key.
// - Crates: `fixedbitset`, `bit-set`, `roaring` (compressed, for huge sparse sets).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench_util::Lcg;
    use std::collections::BTreeSet;

    fn members(s: &BitSet) -> Vec<usize> {
        s.iter().collect()
    }

    #[test]
    fn insert_contains_remove() {
        let mut s = BitSet::new();
        assert!(s.is_empty());
        assert!(s.insert(3));
        assert!(!s.insert(3), "second insert reports already present");
        assert!(s.insert(64));
        assert!(s.insert(1000));
        assert!(s.contains(3) && s.contains(64) && s.contains(1000));
        assert!(!s.contains(4) && !s.contains(63) && !s.contains(65) && !s.contains(1_000_000));
        assert_eq!(s.len(), 3);
        assert!(s.remove(64));
        assert!(!s.remove(64));
        assert!(!s.remove(99_999), "removing past the end is fine");
        assert_eq!(members(&s), vec![3, 1000]);
    }

    #[test]
    fn word_boundaries() {
        let s: BitSet = [0, 63, 64, 127, 128].into_iter().collect();
        assert_eq!(members(&s), vec![0, 63, 64, 127, 128]);
        assert_eq!(s.len(), 5);
    }

    #[test]
    fn with_capacity_starts_empty() {
        let s = BitSet::with_capacity(1000);
        assert!(s.is_empty());
        assert_eq!(s.len(), 0);
        assert_eq!(s, BitSet::new(), "equality ignores trailing zero words");
    }

    #[test]
    fn set_algebra_small() {
        let a: BitSet = [1, 2, 3, 200].into_iter().collect();
        let b: BitSet = [2, 3, 4].into_iter().collect();
        let mut u = a.clone();
        u.union_with(&b);
        assert_eq!(members(&u), vec![1, 2, 3, 4, 200]);
        let mut i = a.clone();
        i.intersect_with(&b);
        assert_eq!(members(&i), vec![2, 3]);
        let mut d = a.clone();
        d.difference_with(&b);
        assert_eq!(members(&d), vec![1, 200]);
        let mut short = b.clone();
        short.union_with(&a); // grows the shorter one
        assert_eq!(short, u);
    }

    #[test]
    fn subset() {
        let a: BitSet = [1, 70].into_iter().collect();
        let b: BitSet = [1, 2, 70, 500].into_iter().collect();
        assert!(a.is_subset(&b));
        assert!(!b.is_subset(&a));
        assert!(BitSet::new().is_subset(&a));
        assert!(BitSet::with_capacity(4096).is_subset(&BitSet::new()));
    }

    #[test]
    fn matches_btreeset_on_random_ops() {
        let mut rng = Lcg(11);
        let mut a = BitSet::new();
        let mut b = BitSet::new();
        let mut ra = BTreeSet::new();
        let mut rb = BTreeSet::new();
        for _ in 0..2_000 {
            let x = rng.below(700) as usize;
            match rng.below(4) {
                0 | 1 => assert_eq!(a.insert(x), ra.insert(x)),
                2 => assert_eq!(a.remove(x), ra.remove(&x)),
                _ => assert_eq!(b.insert(x), rb.insert(x)),
            }
        }
        assert_eq!(members(&a), ra.iter().copied().collect::<Vec<_>>());
        assert_eq!(a.len(), ra.len());
        let mut u = a.clone();
        u.union_with(&b);
        assert_eq!(members(&u), ra.union(&rb).copied().collect::<Vec<_>>());
        let mut i = a.clone();
        i.intersect_with(&b);
        assert_eq!(members(&i), ra.intersection(&rb).copied().collect::<Vec<_>>());
        let mut d = a.clone();
        d.difference_with(&b);
        assert_eq!(members(&d), ra.difference(&rb).copied().collect::<Vec<_>>());
        assert!(i.is_subset(&a));
    }

    #[test]
    #[ignore]
    fn bench_bitset() {
        use crate::bench_util::bench;
        use std::collections::HashSet;
        use std::hint::black_box;
        let n = 100_000;
        let a: BitSet = (0..n).step_by(3).collect();
        let b: BitSet = (0..n).step_by(5).collect();
        let ha: HashSet<usize> = (0..n).step_by(3).collect();
        let hb: HashSet<usize> = (0..n).step_by(5).collect();
        bench("ex13 HashSet intersection count", 30, || black_box(&ha).intersection(&hb).count());
        bench("ex13 BitSet intersect + len", 30, || {
            let mut i = black_box(&a).clone();
            i.intersect_with(&b);
            i.len()
        });
        bench("ex13 BitSet iter sum", 30, || black_box(&a).iter().sum::<usize>());
    }
}
