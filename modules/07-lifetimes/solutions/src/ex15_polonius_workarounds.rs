//! # ex15 — conditional return of a borrow: NLL problem case #3 and its workarounds
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** write four functions whose *obvious* implementation is sound but rejected by
//! today's borrow checker (NLL), and accepted by Polonius (the next-gen checker, still nightly
//! `-Zpolonius`). Find stable workarounds without `unsafe`.
//!
//! The shape of the problem:
//! ```text
//! fn f<'m>(x: &'m mut X) -> &'m mut Y {
//!     if let Some(y) = x.try_get_mut() { return y; }   // borrow flows into return => must last 'm
//!     x.other_mut()                                     // ...so it's "still borrowed" here (E0499)
//! }
//! ```
//! NLL computes ONE region for the first borrow, and because it is returned on one path the
//! region must cover the whole rest of the function, on every path.
//!
//! **Workaround toolbox:**
//! - check with a short, separate borrow first (`contains_key`, `position`, `is_some`), then
//!   borrow again on the path that returns;
//! - use an API that does the branching internally (`entry`);
//! - work with indices and index at the end.
//!
//! **Hints:**
//! 1. `get_default`: `entry(key).or_default()`.
//! 2. `find_or_push`: `position(..)`; on `None` push and use `len() - 1`.
//! 3. `first_long_or_first`: `position(..)`, then `v.get_mut(i)` / `v.first_mut()`.
//! 4. `last_mut`: the natural `while let Some(n) = &mut cur.next { cur = n; } cur` is rejected
//!    (`broken/b17_cursor_last_mut.rs`). Decide with a short borrow (`cur.next.is_some()`) and
//!    take the long `&mut` only on the path that advances the cursor.
//!
//! **Run:** `cargo test -p m07-exercises ex15`

use std::collections::HashMap;

/// Return the value for `key`, inserting an empty String first if absent.
pub fn get_default(map: &mut HashMap<u32, String>, key: u32) -> &mut String {
    // Entry does the "is it there?" branching inside std, returning one `&'m mut`.
    map.entry(key).or_default()
}

/// Return the element equal to `needle`, or push a copy of it and return that.
pub fn find_or_push<'v>(v: &'v mut Vec<String>, needle: &str) -> &'v mut String {
    // `position` takes a SHORT shared borrow that ends before we decide what to return.
    let idx = match v.iter().position(|s| s == needle) {
        Some(i) => i,
        None => {
            v.push(needle.to_owned());
            v.len() - 1
        }
    };
    &mut v[idx]
}

/// First string with at least `min` bytes; otherwise the first string; `None` if empty.
pub fn first_long_or_first(v: &mut [String], min: usize) -> Option<&mut String> {
    match v.iter().position(|s| s.len() >= min) {
        Some(i) => v.get_mut(i),
        None => v.first_mut(),
    }
}

#[derive(Debug)]
pub struct Node {
    pub val: i32,
    pub next: Option<Box<Node>>,
}

impl Node {
    /// Build a list from values (must be non-empty).
    pub fn from_slice(vals: &[i32]) -> Node {
        let (&first, rest) = vals.split_first().expect("non-empty");
        let mut head = Node {
            val: first,
            next: None,
        };
        let mut tail = &mut head;
        for &v in rest {
            // Moving the cursor forward: `tail` is reassigned to a borrow derived from itself.
            tail = tail.next.insert(Box::new(Node { val: v, next: None }));
        }
        head
    }

    pub fn to_vec(&self) -> Vec<i32> {
        let mut out = vec![self.val];
        let mut cur = &self.next;
        while let Some(n) = cur {
            out.push(n.val);
            cur = &n.next;
        }
        out
    }
}

/// Mutable reference to the last node of the list.
pub fn last_mut(head: &mut Node) -> &mut Node {
    let mut cur = head;
    // `is_some()` is a short shared borrow; the long `&mut` borrow is only created on the path
    // that moves the cursor, never on the path that returns `cur`.
    while cur.next.is_some() {
        cur = cur.next.as_mut().expect("checked is_some");
    }
    cur
}

/// Cache lookup in a small Vec-based "map": return the cached value or insert `make()`.
/// (Only one reference input, so rule 2 ties the output to `cache` — no named lifetime needed.)
pub fn get_or_insert_cached(
    cache: &mut Vec<(u32, String)>,
    key: u32,
    make: impl FnOnce() -> String,
) -> &str {
    let idx = match cache.iter().position(|(k, _)| *k == key) {
        Some(i) => i,
        None => {
            cache.push((key, make()));
            cache.len() - 1
        }
    };
    &cache[idx].1
}

// Alternative approaches:
// - The `polonius-the-crab` crate wraps a sound `unsafe` pattern to write the natural code today.
// - With Polonius (`RUSTFLAGS=-Zpolonius` on nightly) the naive versions compile unchanged.
// - Double lookup costs a second hash/scan on one path; it's usually negligible, and `entry`
//   avoids it entirely for HashMap/BTreeMap.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_default_inserts_once() {
        let mut m = HashMap::new();
        get_default(&mut m, 1).push_str("hi");
        get_default(&mut m, 1).push('!');
        assert_eq!(m[&1], "hi!");
        assert_eq!(get_default(&mut m, 2), "");
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn find_or_push_finds_existing() {
        let mut v = vec!["a".to_string(), "b".to_string()];
        find_or_push(&mut v, "b").push('!');
        assert_eq!(v, ["a", "b!"]);
    }

    #[test]
    fn find_or_push_pushes_missing() {
        let mut v = vec!["a".to_string()];
        find_or_push(&mut v, "z").push('?');
        assert_eq!(v, ["a", "z?"]);
        let mut e = Vec::new();
        assert_eq!(find_or_push(&mut e, "x"), "x");
        assert_eq!(e.len(), 1);
    }

    #[test]
    fn first_long_or_first_cases() {
        let mut v = vec!["ab".to_string(), "abcd".to_string(), "abcdef".to_string()];
        first_long_or_first(&mut v, 3).unwrap().push('*');
        assert_eq!(v[1], "abcd*");
        first_long_or_first(&mut v, 100).unwrap().push('#');
        assert_eq!(v[0], "ab#");
        assert!(first_long_or_first(&mut [], 1).is_none());
    }

    #[test]
    fn list_roundtrip_and_last_mut() {
        let mut list = Node::from_slice(&[1, 2, 3]);
        assert_eq!(list.to_vec(), [1, 2, 3]);
        last_mut(&mut list).val = 30;
        last_mut(&mut list).next = Some(Box::new(Node { val: 4, next: None }));
        assert_eq!(list.to_vec(), [1, 2, 30, 4]);
    }

    #[test]
    fn last_mut_single_node() {
        let mut one = Node::from_slice(&[7]);
        last_mut(&mut one).val += 1;
        assert_eq!(one.to_vec(), [8]);
    }

    #[test]
    fn cached_vec_map() {
        let mut cache = Vec::new();
        assert_eq!(get_or_insert_cached(&mut cache, 1, || "one".into()), "one");
        assert_eq!(get_or_insert_cached(&mut cache, 2, || "two".into()), "two");
        assert_eq!(
            get_or_insert_cached(&mut cache, 1, || unreachable!()),
            "one"
        );
        assert_eq!(cache.len(), 2);
    }
}
