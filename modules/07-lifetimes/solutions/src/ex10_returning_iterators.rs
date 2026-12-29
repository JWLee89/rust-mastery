//! # ex10 — returning iterators that borrow
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** return lazy iterators over borrowed data three ways: `impl Iterator` built from
//! adapters, a hand-written iterator struct (`RingIter<'a, T>`), and `IntoIterator for &Ring<T>`
//! so `for x in &ring` works.
//!
//! **Concepts:** `impl Iterator<Item = &'a T>`, edition-2024 capture rules, `move` closures that
//! capture `Copy` data (`n`), custom iterator structs with lifetimes, `ExactSizeIterator`,
//! `impl<'a, T> IntoIterator for &'a Ring<T>`, `'_` in type position (`RingIter<'_, T>`).
//!
//! **Hints:**
//! 1. `words_longer_than`: `split_whitespace().filter(move |w| w.chars().count() > n)` —
//!    without `move` the closure borrows the local `n`, which dies when the function returns.
//! 2. `pairs`: `(0..v.len()).flat_map(move |i| (i + 1..v.len()).map(move |j| (&v[i], &v[j])))`.
//! 3. `Ring<T>` is a buffer viewed as starting at `start`: logical index `k` lives at
//!    `buf[(start + k) % buf.len()]`.
//!
//! **Run:** `cargo test -p m07-exercises ex10`

/// Words (whitespace-separated) with MORE than `n` chars. Borrows `text`.
pub fn words_longer_than(text: &str, n: usize) -> impl Iterator<Item = &str> {
    // `move` copies `n` (usize: Copy) into the closure; `text` is borrowed by the iterator.
    text.split_whitespace()
        .filter(move |w| w.chars().count() > n)
}

/// Even numbers, by reference.
pub fn evens(v: &[i32]) -> impl Iterator<Item = &i32> {
    v.iter().filter(|x| **x % 2 == 0)
}

/// All unordered pairs `(v[i], v[j])` with `i < j`, in lexicographic index order.
pub fn pairs<T>(v: &[T]) -> impl Iterator<Item = (&T, &T)> {
    // Both closures are `move`: the outer captures `v` (a `&[T]`, which is Copy), the inner
    // captures `v` and `i`. Nothing is borrowed from this stack frame.
    (0..v.len()).flat_map(move |i| (i + 1..v.len()).map(move |j| (&v[i], &v[j])))
}

/// A fixed buffer viewed as rotated: logical element 0 is `buf[start]`.
#[derive(Debug, Clone)]
pub struct Ring<T> {
    buf: Vec<T>,
    start: usize,
}

impl<T> Ring<T> {
    /// `start` is taken modulo `buf.len()` (0 for an empty buffer).
    pub fn new(buf: Vec<T>, start: usize) -> Self {
        let start = if buf.is_empty() { 0 } else { start % buf.len() };
        Ring { buf, start }
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// `'_` = "the lifetime of `&self`", written explicitly so readers see the borrow
    /// (rustc lint `elided_lifetimes_in_paths` would flag a bare `RingIter<T>`).
    pub fn iter(&self) -> RingIter<'_, T> {
        RingIter { ring: self, k: 0 }
    }
}

/// Borrowing iterator: just a reference + a cursor. 16 bytes, no allocation.
#[derive(Debug, Clone)]
pub struct RingIter<'a, T> {
    ring: &'a Ring<T>,
    k: usize,
}

impl<'a, T> Iterator for RingIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<&'a T> {
        let ring = self.ring; // copy out the `&'a Ring<T>` so the result borrows for 'a, not &mut self
        if self.k >= ring.buf.len() {
            return None;
        }
        let idx = (ring.start + self.k) % ring.buf.len();
        self.k += 1;
        Some(&ring.buf[idx])
    }

    // Exact size hint lets `collect` pre-allocate and enables ExactSizeIterator.
    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.ring.buf.len() - self.k;
        (left, Some(left))
    }
}

impl<T> ExactSizeIterator for RingIter<'_, T> {}

/// Enables `for x in &ring { .. }` — the std convention (C-ITER in the API guidelines).
impl<'a, T> IntoIterator for &'a Ring<T> {
    type Item = &'a T;
    type IntoIter = RingIter<'a, T>;

    fn into_iter(self) -> RingIter<'a, T> {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_longer_than_counts_chars() {
        let t = "a quick brown fox jumps über alles";
        assert_eq!(
            words_longer_than(t, 4).collect::<Vec<_>>(),
            ["quick", "brown", "jumps", "alles"]
        );
        assert_eq!(
            words_longer_than(t, 3).filter(|w| *w == "über").count(),
            1,
            "4 chars, 5 bytes"
        );
        assert_eq!(words_longer_than("", 0).count(), 0);
    }

    #[test]
    fn evens_by_ref() {
        let v = vec![1, 2, 3, 4, -6];
        let e: Vec<&i32> = evens(&v).collect();
        assert_eq!(e, [&2, &4, &-6]);
        assert!(std::ptr::eq(e[0], &v[1]), "references into v, not copies");
    }

    #[test]
    fn pairs_order_and_count() {
        let v = ['a', 'b', 'c'];
        let p: Vec<(char, char)> = pairs(&v).map(|(x, y)| (*x, *y)).collect();
        assert_eq!(p, [('a', 'b'), ('a', 'c'), ('b', 'c')]);
        assert_eq!(pairs(&[1; 10]).count(), 45);
        assert_eq!(pairs(&[1]).count(), 0);
        assert_eq!(pairs::<u8>(&[]).count(), 0);
    }

    #[test]
    fn ring_iterates_rotated() {
        let r = Ring::new(vec![1, 2, 3, 4], 1);
        assert_eq!(r.iter().copied().collect::<Vec<_>>(), [2, 3, 4, 1]);
        let r = Ring::new(vec![1, 2, 3], 5); // 5 % 3 = 2
        assert_eq!(r.iter().copied().collect::<Vec<_>>(), [3, 1, 2]);
    }

    #[test]
    fn ring_empty() {
        let r: Ring<i32> = Ring::new(vec![], 7);
        assert!(r.is_empty());
        assert_eq!(r.iter().next(), None);
    }

    #[test]
    fn ring_exact_size() {
        let r = Ring::new(vec!['x', 'y', 'z'], 2);
        let mut it = r.iter();
        assert_eq!(it.len(), 3);
        it.next();
        assert_eq!(it.len(), 2);
        assert_eq!(r.len(), 3);
    }

    #[test]
    fn ring_for_loop_via_into_iterator() {
        let r = Ring::new(vec![String::from("a"), String::from("b")], 1);
        let mut out = String::new();
        for s in &r {
            out.push_str(s);
        }
        assert_eq!(out, "ba");
    }

    #[test]
    fn ring_items_outlive_the_iterator() {
        let r = Ring::new(vec![10, 20, 30], 0);
        let first;
        {
            let mut it = r.iter();
            first = it.next();
        }
        assert_eq!(first, Some(&10));
    }
}
