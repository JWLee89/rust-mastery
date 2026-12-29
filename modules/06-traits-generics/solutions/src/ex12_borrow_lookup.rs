//! # ex12 — `Borrow`-aware lookups (why `HashMap<String, V>::get` accepts `&str`)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** Make a `Username` newtype usable as a map key that can be looked up with a plain
//! `&str` **without allocating**, and write generic lookup helpers with the exact bound shape std
//! uses: `K: Borrow<Q>, Q: Hash + Eq + ?Sized`.
//!
//! **Concepts:** `Borrow<Borrowed>` and its contract (borrowed form must have identical
//! `Hash`/`Eq`/`Ord`), `?Sized` (so `Q` can be `str`), `HashMap::get<Q>`, `BTreeMap::get<Q>`,
//! why `AsRef` is *not* used for this, validated newtypes.
//!
//! **Hints (progressive):**
//! 1. `impl Borrow<str> for Username { fn borrow(&self) -> &str { &self.0 } }`.
//! 2. Derived `Hash` on a single-field tuple struct hashes just the field, so `Username("al")` hashes
//!    exactly like `"al"`: the `Borrow` contract holds. Same for derived `Eq`/`Ord`.
//! 3. Generic helper signature:
//!    `fn lookup<'m, K, V, Q>(map: &'m HashMap<K, V>, key: &Q) -> Option<&'m V>
//!     where K: Borrow<Q> + Hash + Eq, Q: Hash + Eq + ?Sized`.
//! 4. A case-insensitive key (ex07) could NOT soundly implement `Borrow<str>`: `"Al"` and `"al"`
//!    would be equal as keys but differ (and hash differently) as `str`.
//!
//! **Run:** `cargo test -p m06-exercises ex12`

use std::borrow::Borrow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;

/// Non-empty, ASCII lowercase letters/digits/underscore, max 16 chars.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Username(String);

impl Username {
    pub fn new(s: &str) -> Result<Self, String> {
        let valid_char = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        if s.is_empty() || s.len() > 16 || !s.chars().all(valid_char) {
            return Err(format!("invalid username: {s:?}"));
        }
        Ok(Self(s.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// The key line: lets `HashMap<Username, _>` / `BTreeMap<Username, _>` / `HashSet<Username>` be
// queried with `&str`. Sound because Hash/Eq/Ord of `Username` == those of the inner `str`.
impl Borrow<str> for Username {
    fn borrow(&self) -> &str {
        &self.0
    }
}

// `AsRef<str>` is the cheap-conversion trait for *function arguments*; it carries no Hash/Eq
// contract, which is why collections use `Borrow` instead. Providing both is common.
impl AsRef<str> for Username {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Default)]
pub struct Directory {
    ids: HashMap<Username, u32>,
}

impl Directory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert; returns the previous id if the user existed.
    pub fn add(&mut self, user: Username, id: u32) -> Option<u32> {
        self.ids.insert(user, id)
    }

    /// Lookup by `&str` — no `Username`/`String` allocation per query.
    pub fn id_of(&self, name: &str) -> Option<u32> {
        self.ids.get(name).copied()
    }

    pub fn remove(&mut self, name: &str) -> Option<u32> {
        self.ids.remove(name)
    }

    /// All usernames sorted.
    pub fn sorted_names(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self.ids.keys().map(Username::as_str).collect();
        v.sort_unstable();
        v
    }
}

/// The exact shape of `HashMap::get`'s bounds, written as a free function.
pub fn lookup<'m, K, V, Q>(map: &'m HashMap<K, V>, key: &Q) -> Option<&'m V>
where
    K: Borrow<Q> + Hash + Eq,
    Q: Hash + Eq + ?Sized,
{
    map.get(key)
}

/// How many of `queries` are present in `set`.
pub fn count_present<K, Q>(set: &HashSet<K>, queries: &[&Q]) -> usize
where
    K: Borrow<Q> + Hash + Eq,
    Q: Hash + Eq + ?Sized,
{
    queries.iter().filter(|q| set.contains(**q)).count()
}

/// Same idea for ordered maps: `BTreeMap::get` needs `K: Borrow<Q> + Ord, Q: Ord + ?Sized`.
pub fn lookup_ordered<'m, K, V, Q>(map: &'m BTreeMap<K, V>, key: &Q) -> Option<&'m V>
where
    K: Borrow<Q> + Ord,
    Q: Ord + ?Sized,
{
    map.get(key)
}

/// `AsRef` in argument position: accept `&[String]`, `&[&str]`, `&[Username]`, ...
pub fn total_len<S: AsRef<str>>(items: &[S]) -> usize {
    items.iter().map(|s| s.as_ref().len()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Username {
        Username::new(s).unwrap()
    }

    #[test]
    fn username_validation() {
        assert!(Username::new("alice_01").is_ok());
        assert!(Username::new("").is_err());
        assert!(Username::new("Alice").is_err());
        assert!(Username::new("has space").is_err());
        assert!(Username::new("a234567890123456").is_ok());
        assert!(Username::new("a2345678901234567").is_err());
        assert_eq!(u("bob").as_str(), "bob");
    }

    #[test]
    fn directory_lookup_with_str() {
        let mut d = Directory::new();
        assert_eq!(d.add(u("alice"), 1), None);
        assert_eq!(d.add(u("bob"), 2), None);
        assert_eq!(d.add(u("alice"), 10), Some(1));
        assert_eq!(d.id_of("alice"), Some(10));
        assert_eq!(d.id_of("carol"), None);
        let owned = String::from("bob");
        assert_eq!(d.id_of(&owned), Some(2));
        assert_eq!(d.remove("bob"), Some(2));
        assert_eq!(d.remove("bob"), None);
        assert_eq!(d.sorted_names(), ["alice"]);
    }

    #[test]
    fn generic_lookup_string_keys_by_str() {
        let mut m: HashMap<String, i32> = HashMap::new();
        m.insert("one".into(), 1);
        assert_eq!(lookup(&m, "one"), Some(&1));
        assert_eq!(lookup(&m, "two"), None);
    }

    #[test]
    fn generic_lookup_username_keys_by_str_and_by_username() {
        let mut m = HashMap::new();
        m.insert(u("zed"), 'z');
        assert_eq!(lookup(&m, "zed"), Some(&'z'));
        assert_eq!(lookup(&m, &u("zed")), Some(&'z')); // reflexive `impl<T> Borrow<T> for T`
    }

    #[test]
    fn generic_lookup_vec_keys_by_slice() {
        let mut m: HashMap<Vec<u8>, &str> = HashMap::new();
        m.insert(vec![1, 2, 3], "abc");
        assert_eq!(lookup(&m, &[1u8, 2, 3][..]), Some(&"abc"));
    }

    #[test]
    fn count_present_in_set() {
        let set: HashSet<Username> = ["a", "b", "c"].into_iter().map(u).collect();
        assert_eq!(count_present(&set, &["a", "x", "c", "c"]), 3);
        assert_eq!(count_present::<Username, str>(&set, &[]), 0);
    }

    #[test]
    fn ordered_lookup() {
        let m: BTreeMap<Username, u8> = [(u("m"), 1), (u("a"), 2)].into_iter().collect();
        assert_eq!(lookup_ordered(&m, "a"), Some(&2));
        assert_eq!(lookup_ordered(&m, "q"), None);
        let keys: Vec<&str> = m.keys().map(|k| k.borrow()).collect();
        assert_eq!(keys, ["a", "m"]);
    }

    #[test]
    fn as_ref_args() {
        assert_eq!(total_len(&["ab", "c"]), 3);
        assert_eq!(total_len(&[String::from("xyz")]), 3);
        assert_eq!(total_len(&[u("bob"), u("al")]), 5);
        assert_eq!(total_len::<&str>(&[]), 0);
    }
}
