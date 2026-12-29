//! # ex08 — `'static`: the bound vs the reference
//!
//! **Difficulty:** ★★
//!
//! **Goal:** internalise that `T: 'static` means "T contains no borrows shorter than `'static`"
//! (owned data qualifies!), while `&'static T` means "a reference valid for the rest of the
//! program". Build a type-keyed map (needs `Any`, which needs `'static`), leak a string on
//! purpose, and use threads (`spawn` needs `'static`, `scope` does not).
//!
//! **Part A — predict** (`static_answers`): does each type satisfy `T: 'static`?
//! ```text
//! 1. String
//! 2. &'static str
//! 3. Vec<&'static str>
//! 4. &'a str          (for some non-'static 'a)
//! 5. Box<dyn Fn()>     (no explicit lifetime written)
//! 6. fn(&str) -> usize (a function pointer)
//! 7. std::cell::Ref<'a, i32>
//! 8. (i32, Option<Box<[u8]>>)
//! ```
//!
//! **Concepts:** `'static` bound, `std::any::{Any, TypeId}`, default trait-object lifetime
//! (`Box<dyn Trait>` = `Box<dyn Trait + 'static>`), `String::leak`, `thread::spawn` vs `thread::scope`.
//!
//! **Hints:**
//! 1. `TypeMap` = `HashMap<TypeId, Box<dyn Any>>`. `Box<dyn Any>::downcast::<T>()` and
//!    `<dyn Any>::downcast_ref::<T>()` recover the concrete type.
//! 2. `String::leak(self) -> &'a mut str` for ANY `'a` you choose (including `'static`).
//! 3. `spawn_sum`: `move` the Vec into the closure. `scoped_sum`: `std::thread::scope(|s| ...)`
//!    and `chunks(..)`; scoped threads can borrow `&[u64]` because the scope joins them.
//!
//! **Run:** `cargo test -p m07-exercises ex08`

use std::any::{Any, TypeId};
use std::collections::HashMap;

/// Part A answers, in the order listed in the module docs.
pub fn static_answers() -> [bool; 8] {
    [
        true,  // 1. String owns its data: no borrows at all
        true,  // 2. a 'static reference is trivially 'static
        true,  // 3. owned Vec of 'static references
        false, // 4. contains a borrow shorter than 'static
        true,  // 5. Box<dyn Fn()> means Box<dyn Fn() + 'static> (default object lifetime)
        true,  // 6. `fn(&str)` = `for<'a> fn(&'a str)`: the lifetime is bound per call, not stored
        false, // 7. Ref<'a, _> borrows a RefCell for 'a
        true,  // 8. all owned
    ]
}

/// A map holding at most one value per TYPE. Classic use: extensions/plugins/"resources" in ECS.
#[derive(Default)]
pub struct TypeMap {
    map: HashMap<TypeId, Box<dyn Any>>,
}

impl TypeMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert `value`, returning the previous value of the same type if any.
    /// `T: 'static` is required by `Any` (a `TypeId` cannot distinguish lifetimes, so allowing
    /// borrowed types would let you downcast `&'short str` into `&'static str` — unsound).
    pub fn insert<T: 'static>(&mut self, value: T) -> Option<T> {
        self.map
            .insert(TypeId::of::<T>(), Box::new(value))
            // The stored box is guaranteed to hold a T (keyed by its TypeId), so downcast succeeds.
            .and_then(|old| old.downcast::<T>().ok())
            .map(|b| *b)
    }

    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.map.get(&TypeId::of::<T>())?.downcast_ref::<T>()
    }

    pub fn get_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.map.get_mut(&TypeId::of::<T>())?.downcast_mut::<T>()
    }

    pub fn remove<T: 'static>(&mut self) -> Option<T> {
        let boxed = self.map.remove(&TypeId::of::<T>())?;
        boxed.downcast::<T>().ok().map(|b| *b)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// Turn an owned String into a `&'static str` by leaking it (never freed).
/// Legit uses: config read once at startup, interned names in a short-lived CLI.
pub fn leak_str(s: String) -> &'static str {
    // `String::leak` (1.72+) avoids the intermediate `into_boxed_str()` shrink-to-fit realloc
    // that `Box::leak(s.into_boxed_str())` may do; excess capacity is leaked too.
    s.leak()
}

/// Sum on a separate OS thread. `thread::spawn<F: FnOnce() -> T + Send + 'static, T: Send + 'static>`:
/// the closure must own everything it uses -> `move`.
pub fn spawn_sum(v: Vec<u64>) -> u64 {
    std::thread::spawn(move || v.iter().sum())
        .join()
        .expect("worker panicked")
}

/// Sum `v` using one scoped thread per chunk of `chunk_len` elements (`chunk_len >= 1`).
/// Scoped threads may borrow from the enclosing stack frame: `scope` joins them all before
/// returning, so the borrow provably ends in time — no `'static` needed.
pub fn scoped_sum(v: &[u64], chunk_len: usize) -> u64 {
    assert!(chunk_len > 0, "chunk_len must be positive");
    std::thread::scope(|s| {
        let handles: Vec<_> = v
            .chunks(chunk_len)
            .map(|chunk| s.spawn(move || chunk.iter().sum::<u64>()))
            .collect(); // collect FIRST so all threads start before we join any
        handles
            .into_iter()
            .map(|h| h.join().expect("worker panicked"))
            .sum()
    })
}

/// Compiles for any `T: 'static` — used by tests to demonstrate which values qualify.
pub fn assert_static<T: 'static>(_: &T) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predict_static() {
        assert_eq!(
            static_answers(),
            [true, true, true, false, true, true, false, true]
        );
    }

    #[test]
    fn owned_values_are_static_bound() {
        let s = String::from("I am heap data that will be freed soon");
        assert!(assert_static(&s)); // T = String: 'static, although `s` dies at end of test
        assert!(assert_static(&vec![1, 2, 3]));
        assert!(assert_static(&"literal"));
    }

    #[test]
    fn typemap_insert_get_replace() {
        let mut m = TypeMap::new();
        assert!(m.is_empty());
        assert_eq!(m.insert(42u32), None);
        assert_eq!(m.insert(String::from("hi")), None);
        assert_eq!(m.insert(7u32), Some(42));
        assert_eq!(m.len(), 2);
        assert_eq!(m.get::<u32>(), Some(&7));
        assert_eq!(m.get::<String>().map(String::as_str), Some("hi"));
        assert_eq!(m.get::<i64>(), None, "u32 and i64 are different types");
    }

    #[test]
    fn typemap_get_mut_and_remove() {
        let mut m = TypeMap::new();
        m.insert(vec![1, 2]);
        m.get_mut::<Vec<i32>>().unwrap().push(3);
        assert_eq!(m.get::<Vec<i32>>(), Some(&vec![1, 2, 3]));
        assert_eq!(m.remove::<Vec<i32>>(), Some(vec![1, 2, 3]));
        assert_eq!(m.remove::<Vec<i32>>(), None);
        assert!(m.is_empty());
    }

    #[test]
    fn typemap_static_refs_are_fine() {
        let mut m = TypeMap::new();
        m.insert::<&'static str>("static ref");
        assert_eq!(m.get::<&'static str>(), Some(&"static ref"));
    }

    #[test]
    fn leaked_str_lives_forever() {
        let r: &'static str;
        {
            let s = format!("built at runtime: {}", 1 + 1);
            r = leak_str(s);
        }
        assert_eq!(r, "built at runtime: 2");
    }

    #[test]
    fn spawn_sum_works() {
        assert_eq!(spawn_sum(vec![]), 0);
        assert_eq!(spawn_sum((1..=100).collect()), 5050);
    }

    #[test]
    fn scoped_sum_borrows() {
        let data: Vec<u64> = (1..=1000).collect();
        assert_eq!(scoped_sum(&data, 1), 500_500);
        assert_eq!(scoped_sum(&data, 333), 500_500);
        assert_eq!(scoped_sum(&data, 5000), 500_500);
        assert_eq!(scoped_sum(&[], 4), 0);
        assert_eq!(data.len(), 1000, "still usable: it was only borrowed");
    }
}
