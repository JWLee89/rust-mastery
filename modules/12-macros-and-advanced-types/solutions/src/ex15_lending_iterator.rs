//! # ex15 — A lending iterator with GATs: `windows_mut` and a buffer-reusing line reader
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** std has `slice::windows` but no `windows_mut`, and it *can't* with `Iterator`:
//! `Iterator::next(&mut self) -> Option<Self::Item>` has no way to tie `Item` to the borrow of
//! `self`, so all items may be alive at once. Overlapping `&mut` windows alive at once would
//! alias. A **lending** iterator hands out items that borrow from the iterator itself, so each
//! item must be dropped before the next `next()` call. That needs a generic associated type:
//!
//! ```text
//! pub trait LendingIterator {
//!     type Item<'a> where Self: 'a;
//!     fn next(&mut self) -> Option<Self::Item<'_>>;
//! }
//! ```
//!
//! Implement:
//! * The trait above plus one provided method, `count(self) -> usize`.
//! * `WindowsMut<'s, T>` created by `windows_mut(slice, size)`: yields `&mut [T]` windows of
//!   `size` elements, advancing by one. Panics if `size == 0` (like `slice::windows`). Yields
//!   nothing if `size > len`. Also an inherent `for_each(self, f: impl FnMut(&mut [T]))`.
//! * `LineReader<R: BufRead>`: lends each line as `&str` (without the trailing `\n` / `\r\n`),
//!   **reusing one internal `String` buffer** (no allocation per line). I/O errors end iteration.
//!   Also an inherent `for_each(self, f: impl FnMut(&str))`.
//!
//! Why are the `for_each`s inherent methods and not one provided trait method? Try it: a bound
//! `F: FnMut(Self::Item<'_>)` means `for<'a> FnMut(Self::Item<'a>)`, which (because of
//! `where Self: 'a`) silently requires `Self: 'static`. A known GAT limitation worth meeting once.
//!
//! **Concepts:** GATs, `where Self: 'a` (see `broken/b08`), why `Iterator` can't lend, reusing
//! buffers (a real performance pattern: `BufRead::read_line` into one `String`), why you can't
//! `collect()` a lending iterator, the HRTB-over-GAT limitation (`for<'a>` + `Self: 'a` => `'static`).
//!
//! **Hints (progressive):**
//! 1. `impl<'s, T> LendingIterator for WindowsMut<'s, T> { type Item<'a> = &'a mut [T] where Self: 'a; ... }`.
//! 2. `next`: `let w = self.slice.get_mut(self.pos..self.pos + self.size)?; self.pos += 1; Some(w)`.
//!    It reborrows `self.slice` for the lifetime of `&mut self`: that's exactly the lending
//!    contract. (A real `Iterator` would need to return `&'s mut [T]`, which is impossible
//!    without `unsafe` for overlapping windows.)
//! 3. `count`/`for_each`: `while let Some(item) = self.next() { ... }`.
//! 4. `LineReader::next`: `self.buf.clear()`, `read_line(&mut self.buf)`; `Ok(0)` or `Err` ->
//!    `None`; then strip `\n` and an optional `\r` and return `Some(&self.buf[..end])`.
//!
//! **Run:** `cargo test -p m12-exercises ex15`

use std::io::BufRead;

/// An iterator whose items may borrow from the iterator itself.
pub trait LendingIterator {
    /// The item type for a borrow of `self` with lifetime `'a`. `where Self: 'a` is required:
    /// a `&'a mut Self` can only exist if `Self` outlives `'a`.
    type Item<'a>
    where
        Self: 'a;

    fn next(&mut self) -> Option<Self::Item<'_>>;

    // Why is there no provided `for_each<F: FnMut(Self::Item<'_>)>` here? That bound means
    // `for<'a> FnMut(Self::Item<'a>)`, and `Item<'a>` carries `where Self: 'a`; "for every 'a,
    // Self: 'a" collapses to `Self: 'static`. Any iterator that borrows (`WindowsMut<'s, T>`)
    // would then be rejected with E0597 "argument requires that `v` is borrowed for `'static`".
    // This is a known limitation of today's GATs; the workaround is an inherent `for_each` per
    // type (below), or more elaborate encodings (see Sabrina Jewson, "The Better Alternative to
    // Lifetime GATs").

    /// Consumes the iterator, counting items.
    fn count(mut self) -> usize
    where
        Self: Sized,
    {
        let mut n = 0;
        while self.next().is_some() {
            n += 1;
        }
        n
    }
}

/// Overlapping mutable windows over a slice.
#[derive(Debug)]
pub struct WindowsMut<'s, T> {
    slice: &'s mut [T],
    size: usize,
    pos: usize,
}

/// `size`-element mutable windows of `slice`, advancing by one.
///
/// # Panics
/// If `size == 0`.
pub fn windows_mut<T>(slice: &mut [T], size: usize) -> WindowsMut<'_, T> {
    assert!(size != 0, "window size must be non-zero");
    WindowsMut {
        slice,
        size,
        pos: 0,
    }
}

impl<T> WindowsMut<'_, T> {
    /// Calls `f` on every window, in order. Inherent (not a trait method), see the trait.
    pub fn for_each(mut self, mut f: impl FnMut(&mut [T])) {
        while let Some(w) = self.next() {
            f(w);
        }
    }
}

impl<T> LendingIterator for WindowsMut<'_, T> {
    type Item<'a>
        = &'a mut [T]
    where
        Self: 'a;

    fn next(&mut self) -> Option<&mut [T]> {
        // `get_mut` returns None once the window would run past the end (and when size > len),
        // so there is no explicit bounds arithmetic to get wrong.
        let w = self.slice.get_mut(self.pos..self.pos + self.size)?;
        self.pos += 1;
        Some(w)
    }
}

/// Lends lines from a reader, reusing one buffer.
#[derive(Debug)]
pub struct LineReader<R> {
    reader: R,
    buf: String,
}

impl<R: BufRead> LineReader<R> {
    pub fn new(reader: R) -> Self {
        LineReader {
            reader,
            buf: String::new(),
        }
    }

    /// Capacity of the internal buffer (lets tests observe that it is reused).
    pub fn buffer_capacity(&self) -> usize {
        self.buf.capacity()
    }
}

impl<R: BufRead> LineReader<R> {
    /// Calls `f` on every line.
    pub fn for_each(mut self, mut f: impl FnMut(&str)) {
        while let Some(line) = self.next() {
            f(line);
        }
    }
}

impl<R: BufRead> LendingIterator for LineReader<R> {
    type Item<'a>
        = &'a str
    where
        Self: 'a;

    fn next(&mut self) -> Option<&str> {
        // Reuse: `clear` keeps the capacity, so after the longest line has been seen, no more
        // allocations happen. `BufRead::lines()` allocates a fresh String per line instead.
        self.buf.clear();
        match self.reader.read_line(&mut self.buf) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                let line = self.buf.strip_suffix('\n').unwrap_or(&self.buf);
                Some(line.strip_suffix('\r').unwrap_or(line))
            }
        }
    }
}

// Alternative approaches: return owned items (`Vec<T>` copies, `String` per line) and use a normal
// `Iterator`: simpler, composable with adapters, but allocates. Or invert control: a method
// `fn for_each_window_mut(slice, size, f: impl FnMut(&mut [T]))` needs no GAT at all and is often
// the pragmatic choice. The `lending-iterator` crate provides adapters (map, filter) for GAT-based
// lending iterators.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_mut_yields_overlapping_windows() {
        let mut v = [1, 2, 3, 4];
        let mut seen = Vec::new();
        let mut it = windows_mut(&mut v, 2);
        while let Some(w) = it.next() {
            seen.push(w.to_vec());
        }
        assert_eq!(seen, [vec![1, 2], vec![2, 3], vec![3, 4]]);
    }

    #[test]
    fn windows_mut_can_mutate_prefix_sums() {
        let mut v = [1, 1, 1, 1, 1];
        let mut it = windows_mut(&mut v, 2);
        while let Some(w) = it.next() {
            w[1] += w[0];
        }
        assert_eq!(v, [1, 2, 3, 4, 5]);
    }

    #[test]
    fn windows_mut_for_each_smoothing() {
        let mut v = [0, 10, 0, 10, 0];
        windows_mut(&mut v, 3).for_each(|w| w[1] = (w[0] + w[1] + w[2]) / 3);
        // Sequential and in place: each window sees the previous window's write.
        assert_eq!(v, [0, 3, 4, 4, 0]);
    }

    #[test]
    fn windows_mut_edge_cases() {
        let mut v = [1, 2, 3];
        assert_eq!(windows_mut(&mut v, 3).count(), 1);
        assert_eq!(windows_mut(&mut v, 4).count(), 0);
        assert_eq!(windows_mut(&mut v, 1).count(), 3);
        let mut empty: [i32; 0] = [];
        assert_eq!(windows_mut(&mut empty, 1).count(), 0);
    }

    #[test]
    #[should_panic(expected = "window size must be non-zero")]
    fn windows_mut_zero_size_panics() {
        let mut v = [1];
        let _ = windows_mut(&mut v, 0);
    }

    #[test]
    fn line_reader_strips_newlines() {
        let input = "alpha\nbeta\r\n\ngamma";
        let mut r = LineReader::new(input.as_bytes());
        let mut lines = Vec::new();
        while let Some(line) = r.next() {
            lines.push(line.to_owned());
        }
        assert_eq!(lines, ["alpha", "beta", "", "gamma"]);
        assert_eq!(r.next(), None);
    }

    #[test]
    fn line_reader_reuses_its_buffer() {
        let long = "x".repeat(100);
        let input = format!("{long}\na\nb\nc\n");
        let mut r = LineReader::new(input.as_bytes());
        assert_eq!(r.next().map(str::len), Some(100));
        let cap = r.buffer_capacity();
        assert!(cap >= 101);
        while r.next().is_some() {}
        assert_eq!(
            r.buffer_capacity(),
            cap,
            "buffer must be reused, not reallocated"
        );
    }

    #[test]
    fn line_reader_count_and_for_each() {
        assert_eq!(LineReader::new("a\nb\nc\n".as_bytes()).count(), 3);
        assert_eq!(LineReader::new("".as_bytes()).count(), 0);
        let mut total = 0;
        LineReader::new("12\n3\n456".as_bytes()).for_each(|l| total += l.len());
        assert_eq!(total, 6);
    }
}
