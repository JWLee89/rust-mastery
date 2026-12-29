//! # ex04 — A generic `Stack<T>` with conditional impls
//!
//! **Difficulty:** ★
//!
//! **Goal:** Build `Stack<T>` on top of `Vec<T>` and give it the standard-trait surface a good
//! collection has: `Default`, `FromIterator`, `IntoIterator` (owned and by reference), `Extend`,
//! and a `Display` impl that exists **only when `T: Display`** ("impl specialization by bounds").
//!
//! **Concepts:** generic structs, `impl<T> Stack<T>`, conditional `impl<T: Display> ...`,
//! `Default` (derive vs manual: `#[derive(Default)]` adds a `T: Default` bound, which is too strict
//! for an empty stack), `FromIterator` (powers `collect`), `IntoIterator` (powers `for`).
//!
//! **Hints (progressive):**
//! 1. `#[derive(Default)]` generates `impl<T: Default> Default for Stack<T>`. An empty stack
//!    doesn't need `T: Default`, so write the impl by hand.
//! 2. `peek` returns `Option<&T>`: `self.items.last()`.
//! 3. For `IntoIterator for &'a Stack<T>`, choose `type IntoIter = std::slice::Iter<'a, T>`.
//!    Iteration order here is bottom-to-top (insertion order) for both owned and borrowed.
//! 4. `Display` format: `[1, 2, 3>` where `>` marks the top; empty is `[>`.
//!
//! **Run:** `cargo test -p m06-exercises ex04`

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stack<T> {
    items: Vec<T>,
}

// Manual impl: no `T: Default` bound needed (derive would add one).
impl<T> Default for Stack<T> {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

impl<T> Stack<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self { items: Vec::with_capacity(cap) }
    }

    pub fn push(&mut self, item: T) {
        self.items.push(item);
    }

    pub fn pop(&mut self) -> Option<T> {
        self.items.pop()
    }

    pub fn peek(&self) -> Option<&T> {
        self.items.last()
    }

    pub fn peek_mut(&mut self) -> Option<&mut T> {
        self.items.last_mut()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    // clippy::len_without_is_empty fires if a public type has `len` but no `is_empty`.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Iterate bottom -> top without consuming.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.items.iter()
    }
}

/// Methods that exist only for some `T`: a separate `impl` block with extra bounds.
impl<T: PartialOrd> Stack<T> {
    /// Largest element, or `None` if empty.
    pub fn max(&self) -> Option<&T> {
        self.items
            .iter()
            .fold(None, |best, x| match best {
                Some(b) if b >= x => Some(b),
                _ => Some(x),
            })
    }
}

/// Exists only when `T: Display` — `Stack<Vec<u8>>` simply won't have `.to_string()`.
impl<T: fmt::Display> fmt::Display for Stack<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[")?;
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            // Forward to the item's own Display so its formatting is respected.
            write!(f, "{item}")?;
        }
        f.write_str(">")
    }
}

impl<T> FromIterator<T> for Stack<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self { items: iter.into_iter().collect() }
    }
}

impl<T> Extend<T> for Stack<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        self.items.extend(iter);
    }
}

impl<T> IntoIterator for Stack<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Stack<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    struct NoDefault(u8); // proves Default for Stack<T> doesn't require T: Default

    #[test]
    fn push_pop_peek_lifo() {
        let mut s = Stack::new();
        assert!(s.is_empty());
        assert_eq!(s.pop(), None::<i32>);
        s.push(1);
        s.push(2);
        s.push(3);
        assert_eq!(s.len(), 3);
        assert_eq!(s.peek(), Some(&3));
        assert_eq!(s.pop(), Some(3));
        assert_eq!(s.pop(), Some(2));
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn peek_mut_modifies_top() {
        let mut s: Stack<String> = Stack::with_capacity(4);
        s.push("a".into());
        if let Some(top) = s.peek_mut() {
            top.push('!');
        }
        assert_eq!(s.peek().map(String::as_str), Some("a!"));
    }

    #[test]
    fn default_without_t_default() {
        let s: Stack<NoDefault> = Stack::default();
        assert!(s.is_empty());
    }

    #[test]
    fn collect_extend_and_iterate() {
        let mut s: Stack<i32> = (1..=3).collect();
        s.extend([4, 5]);
        let borrowed: Vec<&i32> = (&s).into_iter().collect();
        assert_eq!(borrowed, [&1, &2, &3, &4, &5]);
        let mut sum = 0;
        for x in &s {
            sum += x;
        }
        assert_eq!(sum, 15);
        assert_eq!(s.iter().count(), 5);
        let owned: Vec<i32> = s.into_iter().collect();
        assert_eq!(owned, [1, 2, 3, 4, 5]);
    }

    #[test]
    fn display_only_for_display_items() {
        let s: Stack<i32> = [1, 2, 3].into_iter().collect();
        assert_eq!(s.to_string(), "[1, 2, 3>");
        assert_eq!(Stack::<i32>::new().to_string(), "[>");
        let words: Stack<&str> = ["x", "y"].into_iter().collect();
        assert_eq!(format!("{words}"), "[x, y>");
    }

    #[test]
    fn max_with_partial_ord() {
        let s: Stack<f64> = [1.5, -2.0, 9.25, 3.0].into_iter().collect();
        assert_eq!(s.max(), Some(&9.25));
        assert_eq!(Stack::<u8>::new().max(), None);
        // Ties: any of the equal maxima is fine; here they're indistinguishable.
        let t: Stack<i32> = [3, 3, 1].into_iter().collect();
        assert_eq!(t.max(), Some(&3));
    }
}
