//! # ex13 — Newtypes: orphan-rule escape, invariant-keeping `Deref`, typed IDs with `PhantomData`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** Three classic newtypes.
//! - `CommaList(Vec<String>)`: implement `Display` for "a `Vec`" (illegal directly: E0117).
//! - `SortedVec<T>`: always sorted. `Deref<Target = [T]>` gives read-only slice methods for free.
//!   **No `DerefMut`**: that would let users break the invariant (`v[0] = huge`).
//! - `Id<T>`: a `u64` tagged with the entity type, so `Id<User>` and `Id<Order>` can't be mixed.
//!   Hand-written `Clone`/`Copy`/`PartialEq`/`Eq`/`Hash`/`Debug` so they don't require `T: Clone`
//!   etc. (derive would add those bounds and `Id<NotClone>` wouldn't be `Copy`).
//!
//! **Concepts:** newtype pattern, orphan rule, `Deref` + deref coercion (`&SortedVec<T>` -> `&[T]`),
//! method resolution (inherent methods win over deref'd ones), `AsRef<[T]>`, `PhantomData<fn() -> T>`
//! (covariant, and `Send`/`Sync` regardless of `T`), derive-bound pitfalls.
//!
//! **Hints (progressive):**
//! 1. `SortedVec::insert`: `binary_search` returns `Ok(i)` or `Err(i)`; both are valid insertion
//!    points. `unwrap_or_else(|i| i)` collapses them.
//! 2. Give `SortedVec` an inherent `contains` that uses binary search: O(log n) instead of the
//!    slice's linear `contains`. Inherent methods are found *before* auto-deref.
//! 3. `Id<T>`: implement `Clone` as `*self` and `Copy` as an empty impl; neither needs `T: Clone`.
//!
//! **Run:** `cargo test -p m06-exercises ex13`

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::ops::Deref;

/// Displays as `a, b, c` (empty -> empty string).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommaList(pub Vec<String>);

impl fmt::Display for CommaList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Write directly; `self.0.join(", ")` would allocate an intermediate String.
        let mut first = true;
        for s in &self.0 {
            if !first {
                f.write_str(", ")?;
            }
            f.write_str(s)?;
            first = false;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SortedVec<T>(Vec<T>);

impl<T: Ord> SortedVec<T> {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    /// Insert keeping order; duplicates allowed. O(n) due to shifting, O(log n) to find the spot.
    pub fn insert(&mut self, x: T) {
        let i = self.0.binary_search(&x).unwrap_or_else(|i| i);
        self.0.insert(i, x);
    }

    /// Shadows `<[T]>::contains` (linear) with an O(log n) search.
    pub fn contains(&self, x: &T) -> bool {
        self.0.binary_search(x).is_ok()
    }

    pub fn into_inner(self) -> Vec<T> {
        self.0
    }
}

impl<T: Ord> From<Vec<T>> for SortedVec<T> {
    fn from(mut v: Vec<T>) -> Self {
        v.sort_unstable(); // stability is meaningless for a total order on equal keys here
        Self(v)
    }
}

impl<T: Ord> FromIterator<T> for SortedVec<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self::from(iter.into_iter().collect::<Vec<_>>())
    }
}

/// Read-only view. This is the *legitimate* use of `Deref`: a smart wrapper whose target is the
/// natural "contents". Using `Deref` to fake inheritance (struct Dog { animal: Animal } with
/// Deref<Target = Animal>) is an anti-pattern.
impl<T> Deref for SortedVec<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<T> AsRef<[T]> for SortedVec<T> {
    fn as_ref(&self) -> &[T] {
        &self.0
    }
}

/// Any function taking `&[T]` accepts `&SortedVec<T>` via deref coercion.
pub fn sum_slice(xs: &[i64]) -> i64 {
    xs.iter().sum()
}

/// A typed identifier. `PhantomData<fn() -> T>`: "produces T", covariant in T, and does not make
/// `Id<T>` inherit `T`'s auto traits (an `Id<Rc<_>>` is still `Send`).
pub struct Id<T> {
    raw: u64,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    pub const fn new(raw: u64) -> Self {
        Self { raw, _marker: PhantomData }
    }
    pub const fn raw(self) -> u64 {
        self.raw
    }
}

// Manual impls: no bounds on T.
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}
impl<T> Eq for Id<T> {}
impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}
impl<T> fmt::Debug for Id<T> {
    /// `Id<User>(7)` style is nice but `type_name` output isn't stable; print `Id(7)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({})", self.raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::rc::Rc;

    #[test]
    fn comma_list_display() {
        let l = CommaList(vec!["a".into(), "b".into(), "c".into()]);
        assert_eq!(l.to_string(), "a, b, c");
        assert_eq!(CommaList(vec!["solo".into()]).to_string(), "solo");
        assert_eq!(CommaList::default().to_string(), "");
    }

    #[test]
    fn sorted_vec_stays_sorted() {
        let mut s: SortedVec<i32> = vec![5, 1, 4].into();
        s.insert(3);
        s.insert(0);
        s.insert(4);
        s.insert(9);
        assert_eq!(&*s, &[0, 1, 3, 4, 4, 5, 9]);
        assert_eq!(s.clone().into_inner(), vec![0, 1, 3, 4, 4, 5, 9]);
    }

    #[test]
    fn sorted_vec_deref_gives_slice_methods() {
        let s: SortedVec<i64> = [3, 1, 2].into_iter().collect();
        assert_eq!(s.len(), 3); // [T]::len via auto-deref
        assert_eq!(s.first(), Some(&1));
        assert_eq!(s.iter().rev().copied().collect::<Vec<_>>(), [3, 2, 1]);
        assert_eq!(sum_slice(&s), 6); // deref coercion &SortedVec<i64> -> &[i64]
        assert_eq!(s.as_ref(), &[1, 2, 3]);
        assert!(SortedVec::<u8>::new().is_empty());
    }

    #[test]
    fn sorted_vec_inherent_contains() {
        let s: SortedVec<&str> = ["pear", "apple", "fig"].into_iter().collect();
        assert!(s.contains(&"fig"));
        assert!(!s.contains(&"kiwi"));
    }

    struct User;
    struct Order;
    struct NotClone;

    #[test]
    fn ids_are_copy_eq_hash_without_bounds() {
        let a: Id<NotClone> = Id::new(7);
        let b = a; // Copy even though NotClone isn't Clone
        assert_eq!(a, b);
        assert_eq!(a.raw(), 7);
        let set: HashSet<Id<User>> = [Id::new(1), Id::new(2), Id::new(1)].into_iter().collect();
        assert_eq!(set.len(), 2);
        assert_eq!(format!("{:?}", Id::<Order>::new(3)), "Id(3)");
    }

    #[test]
    fn id_is_send_sync_and_zero_overhead() {
        fn assert_send_sync<X: Send + Sync>() {}
        assert_send_sync::<Id<Rc<u8>>>(); // Rc isn't Send, but fn() -> Rc is
        assert_eq!(std::mem::size_of::<Id<User>>(), 8);
    }
}
