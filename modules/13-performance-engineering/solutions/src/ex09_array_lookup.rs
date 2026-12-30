//! # ex09 — Replace `HashMap` with an array when the keys are small
//!
//! **Difficulty:** ★★
//!
//! **Goal:** a `HashMap<char, usize>` for letter counts hashes every key with SipHash, probes a
//! table, and allocates. When keys are small integers (bytes, letters, 2-letter node names,
//! grid coordinates), the key *is* the index: a `[u32; 26]` or `Vec<T>` indexed directly is one
//! load, no hashing, no allocation, and sits in one or two cache lines.
//!
//! **Concepts:** perfect "hashing" by arithmetic (`b - b'a'`), `[T; N]` on the stack, lookup
//! tables of 256 entries for bytes, dense ID interning (`"AA"` → `0..676`), `Option<u16>` niches.
//!
//! **Hints (progressive):**
//! 1. `letter_counts`: `let mut c = [0u32; 26];` and for each ASCII letter
//!    `c[(b.to_ascii_lowercase() - b'a') as usize] += 1`.
//! 2. `is_anagram`: one array, `+1` for `a`, `-1` for `b` (use `i32`), then all zeros?
//! 3. `first_repeated_byte`: a `[bool; 256]` "seen" table indexed by the byte itself.
//! 4. `NameIds`: the key of `[a, b]` (uppercase letters) is `(a - b'A') * 26 + (b - b'A')`, in
//!    `0..676`. Store `Vec<u16>` with a sentinel (`u16::MAX`) or `Vec<Option<u16>>` of len 676.
//!
//! **Run:** `cargo test -p m13-exercises ex09`

use std::collections::HashMap;

/// Provided: the HashMap version.
pub fn letter_counts_map(s: &str) -> HashMap<char, u32> {
    let mut m = HashMap::new();
    for c in s.chars().filter(char::is_ascii_alphabetic) {
        *m.entry(c.to_ascii_lowercase()).or_insert(0) += 1;
    }
    m
}

/// Counts of ASCII letters, case-insensitive: index 0 = 'a', 25 = 'z'. Other bytes ignored.
pub fn letter_counts(s: &str) -> [u32; 26] {
    let mut c = [0u32; 26];
    for b in s.bytes().filter(u8::is_ascii_alphabetic) {
        // The filter proves b is a letter, so the index is in 0..26; LLVM can usually drop the
        // bounds check, and even if not, it is a perfectly predicted branch.
        c[usize::from(b.to_ascii_lowercase() - b'a')] += 1;
    }
    c
}

/// True if `a` and `b` contain the same ASCII letters with the same multiplicities
/// (case-insensitive, non-letters ignored).
pub fn is_anagram(a: &str, b: &str) -> bool {
    let mut diff = [0i32; 26];
    for x in a.bytes().filter(u8::is_ascii_alphabetic) {
        diff[usize::from(x.to_ascii_lowercase() - b'a')] += 1;
    }
    for x in b.bytes().filter(u8::is_ascii_alphabetic) {
        diff[usize::from(x.to_ascii_lowercase() - b'a')] -= 1;
    }
    diff.iter().all(|&d| d == 0)
}

/// The first byte that occurs a second time, scanning left to right.
pub fn first_repeated_byte(s: &[u8]) -> Option<u8> {
    // 256 bytes on the stack = 4 cache lines. A HashSet<u8> would allocate and hash.
    let mut seen = [false; 256];
    // `mem::replace` marks the byte as seen and returns whether it already was, in one step.
    // Indexing a [_; 256] with a u8-derived index can never go out of bounds: no check emitted.
    s.iter()
        .copied()
        .find(|&b| std::mem::replace(&mut seen[usize::from(b)], true))
}

/// Interns two-uppercase-letter names (like two-letter valve names `"AA"`, `"ZZ"`) into dense ids
/// `0, 1, 2, ...` in order of first appearance. Lookups are a single array load.
#[derive(Debug, Clone)]
pub struct NameIds {
    /// Indexed by `(a - b'A') * 26 + (b - b'A')`. `u16::MAX` means "not assigned yet".
    table: Vec<u16>,
    next: u16,
}

const UNSET: u16 = u16::MAX;

impl NameIds {
    pub fn new() -> Self {
        Self {
            table: vec![UNSET; 26 * 26],
            next: 0,
        }
    }

    fn key(name: [u8; 2]) -> usize {
        assert!(
            name.iter().all(u8::is_ascii_uppercase),
            "names must be two uppercase ASCII letters"
        );
        usize::from(name[0] - b'A') * 26 + usize::from(name[1] - b'A')
    }

    /// Return the id of `name`, assigning the next free id on first sight.
    /// Panics if `name` is not two uppercase ASCII letters.
    pub fn intern(&mut self, name: [u8; 2]) -> u16 {
        let slot = &mut self.table[Self::key(name)];
        if *slot == UNSET {
            *slot = self.next;
            self.next += 1;
        }
        *slot
    }

    /// The id of `name` if it was interned. Panics on invalid names like `intern`.
    pub fn get(&self, name: [u8; 2]) -> Option<u16> {
        let id = self.table[Self::key(name)];
        (id != UNSET).then_some(id)
    }

    /// Number of distinct names interned.
    pub fn len(&self) -> usize {
        usize::from(self.next)
    }

    pub fn is_empty(&self) -> bool {
        self.next == 0
    }
}

impl Default for NameIds {
    fn default() -> Self {
        Self::new()
    }
}

// Alternative approaches:
// - For keys that are small but sparse (e.g. grid points within a known bounding box), offset
//   them and index a flat Vec: `(y - min_y) * w + (x - min_x)`.
// - A sentinel (`u16::MAX`) keeps the table at 2 bytes/slot; `Option<u16>` would be 4 bytes
//   (u16 has no niche). `Option<NonZeroU16>` with ids starting at 1 is 2 bytes again.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alloc_counter::count_allocs;

    #[test]
    fn letter_counts_match_map() {
        let s = "Hello, World! The quick brown fox jumps over the lazy dog. ZzZ 123";
        let arr = letter_counts(s);
        let map = letter_counts_map(s);
        for (i, &n) in arr.iter().enumerate() {
            let c = char::from(b'a' + i as u8);
            assert_eq!(n, map.get(&c).copied().unwrap_or(0), "letter {c}");
        }
        assert_eq!(arr[usize::from(b'z' - b'a')], 4);
        assert_eq!(letter_counts(""), [0; 26]);
    }

    #[test]
    fn letter_counts_do_not_allocate() {
        let s = "abc".repeat(1_000);
        let (c, allocs) = count_allocs(|| letter_counts(&s));
        assert_eq!(allocs, 0);
        assert_eq!(&c[..3], &[1_000, 1_000, 1_000]);
    }

    #[test]
    fn anagrams() {
        assert!(is_anagram("listen", "silent"));
        assert!(is_anagram("Dormitory", "dirty room!"));
        assert!(is_anagram("", ""));
        assert!(!is_anagram("aab", "abb"));
        assert!(!is_anagram("abc", "abcd"));
    }

    #[test]
    fn repeated_bytes() {
        assert_eq!(first_repeated_byte(b"abcdefb"), Some(b'b'));
        assert_eq!(first_repeated_byte(b"abba"), Some(b'b'));
        assert_eq!(first_repeated_byte(b"abc"), None);
        assert_eq!(first_repeated_byte(b""), None);
        assert_eq!(first_repeated_byte(&[0, 255, 7, 255]), Some(255));
        assert_eq!(first_repeated_byte(&[0, 0]), Some(0));
    }

    #[test]
    fn name_ids_assign_in_order() {
        let mut ids = NameIds::new();
        assert!(ids.is_empty());
        assert_eq!(ids.intern(*b"AA"), 0);
        assert_eq!(ids.intern(*b"ZZ"), 1);
        assert_eq!(ids.intern(*b"AA"), 0);
        assert_eq!(ids.intern(*b"BC"), 2);
        assert_eq!(ids.len(), 3);
        assert_eq!(ids.get(*b"ZZ"), Some(1));
        assert_eq!(ids.get(*b"QQ"), None);
    }

    #[test]
    fn name_ids_cover_all_676_names() {
        let mut ids = NameIds::default();
        let mut n = 0;
        for a in b'A'..=b'Z' {
            for b in b'A'..=b'Z' {
                assert_eq!(ids.intern([a, b]), n);
                n += 1;
            }
        }
        assert_eq!(ids.len(), 676);
        let ((), allocs) = count_allocs(|| {
            for a in b'A'..=b'Z' {
                assert!(ids.get([a, a]).is_some());
            }
        });
        assert_eq!(allocs, 0);
    }

    #[test]
    #[should_panic(expected = "uppercase")]
    fn name_ids_reject_lowercase() {
        NameIds::new().intern(*b"aa");
    }

    #[test]
    #[ignore]
    fn bench_lookup() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        let text = "The quick brown fox jumps over the lazy dog. ".repeat(20_000);
        bench("ex09 letter_counts_map", 30, || letter_counts_map(black_box(&text)));
        bench("ex09 letter_counts [u32; 26]", 30, || letter_counts(black_box(&text)));
    }
}
