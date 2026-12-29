//! # ex07 — `Hash` and `Eq` must agree: a case-insensitive key
//!
//! **Difficulty:** ★★
//!
//! **Goal:** Implement `CaseInsensitive`, a newtype over `String` whose equality ignores ASCII
//! case. Then implement `Hash` so that **equal values hash equally** (`k1 == k2 ⇒ hash(k1) ==
//! hash(k2)`). If you derive `Hash` but hand-write `PartialEq`, `HashSet` silently breaks.
//!
//! **Concepts:** `PartialEq`/`Eq`, `Hash`/`Hasher`, the Eq/Hash consistency contract (clippy:
//! `derived_hash_with_manual_eq`), `PartialOrd`/`Ord` consistency, newtypes, `HashSet`/`HashMap`.
//!
//! **Hints (progressive):**
//! 1. `eq_ignore_ascii_case` is on `str`.
//! 2. In `hash`, feed the *normalized* form to the hasher without allocating: hash each byte
//!    after `to_ascii_lowercase()` with `state.write_u8(..)`.
//! 3. `str`'s own `Hash` writes the bytes then a `0xff` terminator so `("ab","c")` and `("a","bc")`
//!    hash differently in tuples. Do the same (write a `0xff` after the bytes).
//! 4. `Ord`: compare the lowercase bytes lexicographically: `Iterator::cmp` on two byte iterators.
//!
//! **Run:** `cargo test -p m06-exercises ex07`

use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone)]
pub struct CaseInsensitive(pub String);

impl CaseInsensitive {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    fn folded(&self) -> impl Iterator<Item = u8> + '_ {
        self.0.bytes().map(|b| b.to_ascii_lowercase())
    }
}

impl PartialEq for CaseInsensitive {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}
impl Eq for CaseInsensitive {}

impl Hash for CaseInsensitive {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Hash exactly what `eq` compares: the case-folded bytes. No allocation.
        for b in self.folded() {
            state.write_u8(b);
        }
        // Prefix-freedom, mirroring `impl Hash for str`.
        state.write_u8(0xff);
    }
}

impl Ord for CaseInsensitive {
    fn cmp(&self, other: &Self) -> Ordering {
        self.folded().cmp(other.folded())
    }
}
impl PartialOrd for CaseInsensitive {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Count words case-insensitively. The map key keeps the spelling of the *first* occurrence.
pub fn word_counts(text: &str) -> HashMap<CaseInsensitive, usize> {
    let mut map = HashMap::new();
    for w in text.split_whitespace() {
        // `entry` hashes once; the key is only stored if it's new, so first spelling wins.
        *map.entry(CaseInsensitive::new(w)).or_insert(0) += 1;
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::DefaultHasher;
    use std::collections::{BTreeSet, HashSet};

    fn h<T: Hash>(t: &T) -> u64 {
        let mut s = DefaultHasher::new();
        t.hash(&mut s);
        s.finish()
    }

    #[test]
    fn eq_ignores_ascii_case() {
        assert_eq!(CaseInsensitive::new("Rust"), CaseInsensitive::new("rUST"));
        assert_ne!(CaseInsensitive::new("Rust"), CaseInsensitive::new("Rusty"));
    }

    #[test]
    fn equal_values_hash_equal() {
        for (a, b) in [("Hello", "hELLO"), ("", ""), ("ABC123", "abc123")] {
            assert_eq!(h(&CaseInsensitive::new(a)), h(&CaseInsensitive::new(b)), "{a} vs {b}");
        }
    }

    #[test]
    fn hash_is_prefix_free_in_tuples() {
        let x = (CaseInsensitive::new("ab"), CaseInsensitive::new("c"));
        let y = (CaseInsensitive::new("a"), CaseInsensitive::new("bc"));
        assert_ne!(h(&x), h(&y));
    }

    #[test]
    fn hashset_dedups_case_insensitively() {
        let set: HashSet<CaseInsensitive> =
            ["Apple", "APPLE", "apple", "Banana"].into_iter().map(CaseInsensitive::new).collect();
        assert_eq!(set.len(), 2);
        assert!(set.contains(&CaseInsensitive::new("bAnAnA")));
    }

    #[test]
    fn ord_is_case_insensitive_and_consistent_with_eq() {
        let a = CaseInsensitive::new("apple");
        let b = CaseInsensitive::new("Banana");
        assert!(a < b, "'apple' < 'Banana' ignoring case (plain String order says otherwise)");
        assert_eq!(CaseInsensitive::new("X").cmp(&CaseInsensitive::new("x")), Ordering::Equal);
        // `insert` is documented to keep the existing element when an equal one is present.
        // (Don't rely on which duplicate `collect()` keeps: that's unspecified.)
        let mut set = BTreeSet::new();
        for w in ["b", "A", "a", "C"] {
            set.insert(CaseInsensitive::new(w));
        }
        let v: Vec<&str> = set.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(v, ["A", "b", "C"]);
    }

    #[test]
    fn word_counts_first_spelling_wins() {
        let m = word_counts("The cat saw THE dog the end");
        assert_eq!(m.len(), 5);
        assert_eq!(m[&CaseInsensitive::new("the")], 3);
        let key = m.keys().find(|k| k.0.eq_ignore_ascii_case("the")).unwrap();
        assert_eq!(key.0, "The");
        assert!(word_counts("   ").is_empty());
    }
}
