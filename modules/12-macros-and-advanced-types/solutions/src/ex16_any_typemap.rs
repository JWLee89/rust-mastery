//! # ex16 — `Any` and downcasting: a type-keyed map (`TypeId -> Box<dyn Any>`)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** web frameworks (axum/actix "extensions"), ECS game engines and plugin systems store
//! "one value per type" in a map keyed by `TypeId`. Build one:
//!
//! * `TypeMap::insert<T: Any>(&mut self, value: T) -> Option<T>` (returns the previous `T`).
//! * `get<T>() -> Option<&T>`, `get_mut<T>() -> Option<&mut T>`, `remove<T>() -> Option<T>`,
//!   `contains<T>() -> bool`, `len`, `is_empty`.
//! * `get_or_insert_with<T>(f) -> &mut T`.
//! * Free functions: `describe(&dyn Any) -> String` (`"i32: 5"`, `"String: \"hi\""`,
//!   `"&str: \"hi\""`, otherwise `"unknown"`), and `sum_numbers(&[Box<dyn Any>]) -> i64` that adds
//!   every `i32`, `i64` and `u8`, ignoring other types.
//!
//! **Concepts:** `TypeId::of::<T>()`, `dyn Any`, `downcast_ref`/`downcast_mut`/`Box::downcast`,
//! the `'static` requirement (see `broken/b10`), the **`Box<dyn Any>` gotcha** (calling
//! `type_id()` on the box itself), `Entry` API with type-erased values, when `Any` is a smell.
//!
//! **Hints (progressive):**
//! 1. Field: `map: HashMap<TypeId, Box<dyn Any>>`. `T: Any` already implies `T: 'static`.
//! 2. `insert`: `self.map.insert(TypeId::of::<T>(), Box::new(value))` returns the old box;
//!    `.and_then(|old| old.downcast::<T>().ok()).map(|b| *b)`.
//! 3. `get`: `self.map.get(&TypeId::of::<T>())?.downcast_ref::<T>()`. The downcast cannot fail
//!    given how we insert, but it's checked anyway: no `unsafe` needed.
//! 4. `get_or_insert_with`: `self.map.entry(TypeId::of::<T>()).or_insert_with(|| Box::new(f()))`
//!    then `downcast_mut::<T>().expect(...)`.
//! 5. `describe`: chain `if let Some(x) = v.downcast_ref::<i32>() { ... } else if ...`.
//!
//! **Run:** `cargo test -p m12-exercises ex16`

use std::any::{Any, TypeId};
use std::collections::HashMap;

/// A map holding at most one value per type.
#[derive(Debug, Default)]
pub struct TypeMap {
    map: HashMap<TypeId, Box<dyn Any>>,
}

impl TypeMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts `value`, returning the previously stored value of the same type, if any.
    pub fn insert<T: Any>(&mut self, value: T) -> Option<T> {
        self.map
            .insert(TypeId::of::<T>(), Box::new(value))
            // `Box<dyn Any>::downcast` returns `Result<Box<T>, Box<dyn Any>>`; then move out.
            .and_then(|old| old.downcast::<T>().ok())
            .map(|boxed| *boxed)
    }

    pub fn get<T: Any>(&self) -> Option<&T> {
        // `downcast_ref` compares the stored value's TypeId with T's: one integer comparison.
        self.map.get(&TypeId::of::<T>())?.downcast_ref::<T>()
    }

    pub fn get_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.map.get_mut(&TypeId::of::<T>())?.downcast_mut::<T>()
    }

    pub fn remove<T: Any>(&mut self) -> Option<T> {
        self.map
            .remove(&TypeId::of::<T>())
            .and_then(|b| b.downcast::<T>().ok())
            .map(|b| *b)
    }

    pub fn contains<T: Any>(&self) -> bool {
        self.map.contains_key(&TypeId::of::<T>())
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Returns the stored `T`, inserting `f()` first if absent. `f` runs only when needed.
    pub fn get_or_insert_with<T: Any>(&mut self, f: impl FnOnce() -> T) -> &mut T {
        self.map
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(f()))
            .downcast_mut::<T>()
            // Invariant: the key is TypeId::of::<T>(), so the value is a T.
            .expect("TypeMap invariant: value type matches its TypeId key")
    }
}

/// Describes a type-erased value.
pub fn describe(v: &dyn Any) -> String {
    if let Some(x) = v.downcast_ref::<i32>() {
        format!("i32: {x}")
    } else if let Some(s) = v.downcast_ref::<String>() {
        format!("String: {s:?}")
    } else if let Some(s) = v.downcast_ref::<&'static str>() {
        format!("&str: {s:?}")
    } else {
        "unknown".to_string()
    }
}

/// Sums every `i32`, `i64` and `u8` in the list; other types are ignored.
pub fn sum_numbers(items: &[Box<dyn Any>]) -> i64 {
    items
        .iter()
        .map(|item| {
            // `&**item` (or `item.as_ref()`) reaches the `dyn Any` INSIDE the box. Calling
            // `item.downcast_ref()` directly also works here (Box<dyn Any> derefs for method
            // calls on `dyn Any`), but passing `&item` where a `&dyn Any` is expected would erase
            // the *Box itself*. See the gotcha test.
            let any: &dyn Any = &**item;
            if let Some(&x) = any.downcast_ref::<i32>() {
                i64::from(x)
            } else if let Some(&x) = any.downcast_ref::<i64>() {
                x
            } else if let Some(&x) = any.downcast_ref::<u8>() {
                i64::from(x)
            } else {
                0
            }
        })
        .sum()
}

// Alternative approaches: if the set of types is known, an `enum` is faster, exhaustive and
// needs no downcasting. `Any` is for *open* sets of types (plugins, framework extensions). For
// sharing across threads use `Box<dyn Any + Send + Sync>` (both `downcast_ref` and `Box::downcast`
// exist for those too).

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Clone)]
    struct Config {
        verbose: bool,
    }

    #[derive(Debug, PartialEq)]
    struct Counter(u32);

    #[test]
    fn insert_and_get_by_type() {
        let mut m = TypeMap::new();
        assert!(m.is_empty());
        assert_eq!(m.insert(Config { verbose: true }), None);
        assert_eq!(m.insert(42u32), None);
        assert_eq!(m.insert("name"), None);
        assert_eq!(m.len(), 3);
        assert_eq!(m.get::<Config>(), Some(&Config { verbose: true }));
        assert_eq!(m.get::<u32>(), Some(&42));
        assert_eq!(m.get::<&str>(), Some(&"name"));
        assert_eq!(m.get::<u64>(), None, "u32 and u64 are different keys");
    }

    #[test]
    fn insert_replaces_and_returns_old() {
        let mut m = TypeMap::new();
        m.insert(Counter(1));
        assert_eq!(m.insert(Counter(2)), Some(Counter(1)));
        assert_eq!(m.len(), 1);
        assert_eq!(m.get::<Counter>(), Some(&Counter(2)));
    }

    #[test]
    fn get_mut_and_remove() {
        let mut m = TypeMap::new();
        m.insert(Counter(0));
        if let Some(c) = m.get_mut::<Counter>() {
            c.0 += 5;
        }
        assert!(m.contains::<Counter>());
        assert_eq!(m.remove::<Counter>(), Some(Counter(5)));
        assert!(!m.contains::<Counter>());
        assert_eq!(m.remove::<Counter>(), None);
        assert!(m.get_mut::<Counter>().is_none());
    }

    #[test]
    fn get_or_insert_with_is_lazy() {
        let mut m = TypeMap::new();
        let mut calls = 0;
        m.get_or_insert_with(|| {
            calls += 1;
            Counter(10)
        })
        .0 += 1;
        m.get_or_insert_with(|| {
            calls += 1;
            Counter(100)
        })
        .0 += 1;
        assert_eq!(calls, 1);
        assert_eq!(m.get::<Counter>(), Some(&Counter(12)));
    }

    #[test]
    fn describe_values() {
        assert_eq!(describe(&5i32), "i32: 5");
        assert_eq!(describe(&String::from("hi")), "String: \"hi\"");
        assert_eq!(describe(&"hi"), "&str: \"hi\"");
        assert_eq!(describe(&5u8), "unknown");
    }

    #[test]
    fn box_dyn_any_gotcha() {
        let boxed: Box<dyn Any> = Box::new(5i32);
        // Correct: deref to the value inside the box.
        assert_eq!(describe(&*boxed), "i32: 5");
        // Wrong: `&boxed` is `&Box<dyn Any>`, and `Box<dyn Any>` is itself `'static + Any`, so it
        // coerces to `&dyn Any` whose concrete type is... the Box.
        assert_eq!(describe(&boxed), "unknown");
        assert_ne!((&boxed as &dyn Any).type_id(), TypeId::of::<i32>());
    }

    #[test]
    fn sum_heterogeneous_numbers() {
        let items: Vec<Box<dyn Any>> = vec![
            Box::new(1i32),
            Box::new(2i64),
            Box::new(3u8),
            Box::new("ignored"),
            Box::new(4.5f64),
            Box::new(-10i32),
        ];
        assert_eq!(sum_numbers(&items), -4);
        assert_eq!(sum_numbers(&[]), 0);
    }
}
