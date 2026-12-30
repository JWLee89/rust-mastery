//! # ex15 — A fast hasher: implement FxHash
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** std's `HashMap` defaults to SipHash-1-3 with random keys (`RandomState`): resistant
//! to HashDoS attacks from untrusted input, but slow for small keys like `u32` or short strings.
//! The Rust compiler itself uses **FxHash**: one rotate, one xor and one multiply per word.
//! Implement the classic FxHash (the algorithm of `rustc-hash` 1.x), plug it into `HashMap` with
//! `BuildHasherDefault`, and benchmark it against the default.
//!
//! **Concepts:** the `Hasher` trait (`write`, `finish`, specialised `write_u64` & friends),
//! `BuildHasher` / `BuildHasherDefault`, `HashMap<K, V, S>`'s third type parameter,
//! `HashMap::default()` vs `HashMap::new()`, `as_chunks`, `u64::from_le_bytes`, wrapping math.
//!
//! **Algorithm (per 64-bit word `w`):**
//! `hash = (hash.rotate_left(5) ^ w).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95)`
//!
//! **Hints (progressive):**
//! 1. `add_to_hash(&mut self, w: u64)` implements the line above; everything else calls it.
//! 2. `write_u64(x)`: `add_to_hash(x)`. `write_u32`/`write_u8`/`write_usize`: widen and call it.
//!    Integer keys hash through these, skipping the byte loop entirely.
//! 3. `write(bytes)`: `let (words, rest) = bytes.as_chunks::<8>();` add each
//!    `u64::from_le_bytes(*w)`, then add each remaining byte as its own word.
//! 4. `FxHashMap::default()` — not `new()`, which only exists for the default `RandomState`.
//!
//! **Run:** `cargo test -p m13-exercises ex15`
//! **Bench:** `cargo test --release -p m13-exercises ex15 -- --ignored --nocapture`

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

/// The FxHash state: a single `u64`. Start at 0 (`Default`).
#[derive(Debug, Default, Clone, Copy)]
pub struct FxHasher {
    hash: u64,
}

impl FxHasher {
    #[inline]
    fn add_to_hash(&mut self, w: u64) {
        self.hash = (self.hash.rotate_left(5) ^ w).wrapping_mul(SEED);
    }
}

impl Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        // 8 bytes per step; the chunk is a `&[u8; 8]`, so from_le_bytes needs no length check.
        let (words, rest) = bytes.as_chunks::<8>();
        for w in words {
            self.add_to_hash(u64::from_le_bytes(*w));
        }
        for &b in rest {
            self.add_to_hash(u64::from(b));
        }
    }

    // The specialised methods are what make integer keys fast: `u32::hash` calls `write_u32`,
    // which by default would go through `write(&x.to_ne_bytes())` and the byte loop.
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add_to_hash(u64::from(i));
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add_to_hash(u64::from(i));
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add_to_hash(i);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add_to_hash(i as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.hash
    }
}

/// `BuildHasherDefault<H>` builds a fresh `H::default()` per hash: zero-sized, no randomness.
pub type FxBuildHasher = BuildHasherDefault<FxHasher>;
pub type FxHashMap<K, V> = HashMap<K, V, FxBuildHasher>;
pub type FxHashSet<T> = HashSet<T, FxBuildHasher>;

/// Hash a single value with FxHash (handy for tests and for content-addressed caches).
pub fn fx_hash<T: std::hash::Hash + ?Sized>(value: &T) -> u64 {
    let mut h = FxHasher::default();
    value.hash(&mut h);
    h.finish()
}

/// Word frequencies (split on ASCII whitespace), keyed by slices of the input: no per-word
/// allocation *and* a cheap hash.
pub fn word_freq_fx(text: &str) -> FxHashMap<&str, usize> {
    let mut m = FxHashMap::default();
    for w in text.split_ascii_whitespace() {
        *m.entry(w).or_insert(0) += 1;
    }
    m
}

/// Provided: the same with the default SipHash.
pub fn word_freq_std(text: &str) -> HashMap<&str, usize> {
    let mut m = HashMap::new();
    for w in text.split_ascii_whitespace() {
        *m.entry(w).or_insert(0) += 1;
    }
    m
}

// Alternative approaches:
// - In real projects: `rustc_hash::FxHashMap` (note: rustc-hash 2.x uses an improved
//   algorithm), `ahash::AHashMap` (AES-based, fast and DoS-resistant-ish), or `foldhash`
//   (what `hashbrown` uses by default today).
// - Never use a non-randomised hasher for maps keyed by attacker-controlled data (HTTP headers,
//   user names): an attacker can force every key into one bucket. Trusted input is not an attacker.
// - Keys that are already uniformly random (UUIDs, hashes) can use an identity hasher.

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::{BuildHasher, Hash};
    use std::mem::size_of;

    #[test]
    fn single_word_known_values() {
        let mut h = FxHasher::default();
        assert_eq!(h.finish(), 0);
        h.write_u64(1);
        assert_eq!(h.finish(), SEED); // (0.rotl(5) ^ 1) * SEED
        h.write_u64(0);
        assert_eq!(h.finish(), SEED.rotate_left(5).wrapping_mul(SEED));
    }

    #[test]
    fn narrow_ints_widen_to_the_same_word() {
        let mut a = FxHasher::default();
        a.write_u8(200);
        let mut b = FxHasher::default();
        b.write_u32(200);
        let mut c = FxHasher::default();
        c.write_usize(200);
        assert_eq!(a.finish(), b.finish());
        assert_eq!(b.finish(), c.finish());
        assert_eq!(a.finish(), 200u64.wrapping_mul(SEED));
    }

    #[test]
    fn write_processes_le_words_then_bytes() {
        let bytes = [1u8, 0, 0, 0, 0, 0, 0, 0, 7, 9];
        let mut h = FxHasher::default();
        h.write(&bytes);
        let mut want = FxHasher::default();
        want.write_u64(1);
        want.write_u64(7);
        want.write_u64(9);
        assert_eq!(h.finish(), want.finish());
        let mut empty = FxHasher::default();
        empty.write(&[]);
        assert_eq!(empty.finish(), 0);
    }

    #[test]
    fn deterministic_and_discriminating() {
        assert_eq!(fx_hash("hello"), fx_hash("hello"));
        assert_ne!(fx_hash("hello"), fx_hash("hellp"));
        assert_ne!(fx_hash(&1u64), fx_hash(&2u64));
        // `str::hash` appends a 0xff terminator byte so ("ab","c") and ("a","bc") differ.
        assert_ne!(fx_hash(&("ab", "c")), fx_hash(&("a", "bc")));
        // The build hasher is deterministic too (unlike RandomState).
        let bh = FxBuildHasher::default();
        assert_eq!(bh.hash_one(42u32), fx_hash(&42u32));
    }

    #[test]
    fn build_hasher_is_zero_sized() {
        assert_eq!(size_of::<FxBuildHasher>(), 0);
        assert_eq!(size_of::<FxHasher>(), 8);
    }

    #[test]
    fn works_as_a_hashmap_and_hashset() {
        let mut m: FxHashMap<u32, &str> = FxHashMap::default();
        for i in 0..10_000 {
            m.insert(i, if i % 2 == 0 { "even" } else { "odd" });
        }
        assert_eq!(m.len(), 10_000);
        assert_eq!(m[&9_999], "odd");
        let s: FxHashSet<(i32, i32)> = (0..100).map(|i| (i, -i)).collect();
        assert!(s.contains(&(42, -42)));
        assert!(!s.contains(&(42, 42)));
    }

    #[test]
    fn word_freq_matches_std() {
        let text = "a b a c b a  \n d";
        let fx = word_freq_fx(text);
        let std = word_freq_std(text);
        assert_eq!(fx.len(), std.len());
        for (k, v) in &std {
            assert_eq!(fx[k], *v);
        }
        assert_eq!(fx["a"], 3);
    }

    #[test]
    fn hash_trait_routes_integers_to_write_u64() {
        // If `write_u64` were not overridden, u64::hash would go through `write` with 8 bytes:
        // same value here by construction, which is a good consistency check of both paths.
        let mut via_hash = FxHasher::default();
        0xDEAD_BEEFu64.hash(&mut via_hash);
        let mut via_bytes = FxHasher::default();
        via_bytes.write(&0xDEAD_BEEFu64.to_le_bytes());
        assert_eq!(via_hash.finish(), via_bytes.finish());
    }

    #[test]
    #[ignore]
    fn bench_hashers() {
        use crate::bench_util::{Lcg, bench};
        use std::hint::black_box;
        let mut rng = Lcg(4);
        let keys: Vec<u32> = (0..200_000).map(|_| rng.below(50_000) as u32).collect();
        bench("ex15 HashMap<u32> SipHash", 20, || {
            let mut m = HashMap::new();
            for &k in black_box(&keys) {
                *m.entry(k).or_insert(0u32) += 1;
            }
            m.len()
        });
        bench("ex15 HashMap<u32> FxHash", 20, || {
            let mut m = FxHashMap::default();
            for &k in black_box(&keys) {
                *m.entry(k).or_insert(0u32) += 1;
            }
            m.len()
        });
        let text = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do ".repeat(20_000);
        bench("ex15 word_freq_std", 20, || word_freq_std(black_box(&text)).len());
        bench("ex15 word_freq_fx", 20, || word_freq_fx(black_box(&text)).len());
    }
}
