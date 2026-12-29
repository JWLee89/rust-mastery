//! # ex05 — An `ArrayVec`: a Vec that lives on the stack
//!
//! **Difficulty:** ★★
//!
//! **Goal:** many collections in hot code are tiny and bounded: the 4 neighbours of a grid cell,
//! the ≤ 8 digits of a number, the moves of a chess piece. Allocating a `Vec` for each is pure
//! overhead. Build a fixed-capacity, stack-allocated vector (the idea behind the `arrayvec` and
//! `smallvec` crates) with const generics, then use it for grid neighbours.
//!
//! **Concepts:** const generics (`const N: usize`), `[T; N]` storage, `Deref<Target = [T]>` to
//! inherit every slice method for free, `Result` for capacity overflow, zero heap allocation.
//!
//! **Hints (progressive):**
//! 1. Storage: `items: [T; N]` plus `len: usize`. Requiring `T: Copy + Default` lets you
//!    initialise with `[T::default(); N]` and avoid `MaybeUninit` (that is Module 11's job).
//! 2. `push` returns `Err(value)` when full, handing the value back (like `arrayvec::try_push`).
//! 3. Implement `Deref` (and `DerefMut`) to `&self.items[..self.len]`. Now `.iter()`, `.len()`,
//!    `.contains()`, indexing, `sort()` all just work.
//! 4. `neighbors4`: check each direction with `checked_sub` / `< w` and push the valid ones.
//!
//! **Run:** `cargo test -p m13-exercises ex05`

use std::ops::{Deref, DerefMut};

/// A vector with inline storage for at most `N` elements. Never allocates.
#[derive(Debug, Clone, Copy)]
pub struct ArrayVec<T: Copy + Default, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Copy + Default, const N: usize> ArrayVec<T, N> {
    pub fn new() -> Self {
        Self {
            items: [T::default(); N],
            len: 0,
        }
    }

    pub const fn capacity(&self) -> usize {
        N
    }

    pub fn is_full(&self) -> bool {
        self.len == N
    }

    /// Append; if full, give the value back as `Err(value)`.
    pub fn push(&mut self, value: T) -> Result<(), T> {
        if self.len == N {
            return Err(value);
        }
        self.items[self.len] = value;
        self.len += 1;
        Ok(())
    }

    pub fn pop(&mut self) -> Option<T> {
        // `checked_sub` handles the empty case without a separate branch on len == 0.
        self.len = self.len.checked_sub(1)?;
        Some(self.items[self.len])
    }

    pub fn clear(&mut self) {
        self.len = 0; // T: Copy, so nothing to drop
    }
}

impl<T: Copy + Default, const N: usize> Default for ArrayVec<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy + Default, const N: usize> Deref for ArrayVec<T, N> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.items[..self.len]
    }
}

impl<T: Copy + Default, const N: usize> DerefMut for ArrayVec<T, N> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.items[..self.len]
    }
}

impl<T: Copy + Default + PartialEq, const N: usize> PartialEq for ArrayVec<T, N> {
    fn eq(&self, other: &Self) -> bool {
        // Compare only the live prefix; stale elements past `len` must not matter.
        **self == **other
    }
}

/// The in-bounds 4-neighbours (up, down, left, right — in that order) of cell `(x, y)` in a
/// `w × h` grid, as flat indices `y * w + x`. No heap allocation.
pub fn neighbors4(x: usize, y: usize, w: usize, h: usize) -> ArrayVec<usize, 4> {
    let mut out = ArrayVec::new();
    // `push` can't fail: at most 4 pushes into capacity 4. `let _ =` documents that we know.
    if y > 0 {
        let _ = out.push((y - 1) * w + x);
    }
    if y + 1 < h {
        let _ = out.push((y + 1) * w + x);
    }
    if x > 0 {
        let _ = out.push(y * w + x - 1);
    }
    if x + 1 < w {
        let _ = out.push(y * w + x + 1);
    }
    out
}

/// Provided: the allocating version for comparison.
pub fn neighbors4_vec(x: usize, y: usize, w: usize, h: usize) -> Vec<usize> {
    let mut out = Vec::new();
    if y > 0 {
        out.push((y - 1) * w + x);
    }
    if y + 1 < h {
        out.push((y + 1) * w + x);
    }
    if x > 0 {
        out.push(y * w + x - 1);
    }
    if x + 1 < w {
        out.push(y * w + x + 1);
    }
    out
}

// Alternative approaches:
// - `arrayvec::ArrayVec<T, N>` supports non-Copy T via MaybeUninit; `smallvec::SmallVec<[T; N]>`
//   spills to the heap instead of failing when full.
// - For neighbours specifically, an iterator over a fixed `[(dx, dy); 4]` table with
//   `filter_map` also avoids allocation.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alloc_counter::count_allocs;

    #[test]
    fn push_pop_and_len() {
        let mut v: ArrayVec<u32, 3> = ArrayVec::new();
        assert!(v.is_empty());
        assert_eq!(v.capacity(), 3);
        assert_eq!(v.push(1), Ok(()));
        assert_eq!(v.push(2), Ok(()));
        assert_eq!(v.len(), 2);
        assert_eq!(v.pop(), Some(2));
        assert_eq!(v.pop(), Some(1));
        assert_eq!(v.pop(), None);
        assert_eq!(v.len(), 0);
    }

    #[test]
    fn push_when_full_returns_value() {
        let mut v: ArrayVec<char, 2> = ArrayVec::new();
        v.push('a').unwrap();
        v.push('b').unwrap();
        assert!(v.is_full());
        assert_eq!(v.push('c'), Err('c'));
        assert_eq!(&*v, &['a', 'b']);
    }

    #[test]
    fn zero_capacity() {
        let mut v: ArrayVec<u8, 0> = ArrayVec::new();
        assert!(v.is_full());
        assert_eq!(v.push(1), Err(1));
        assert_eq!(v.pop(), None);
    }

    #[test]
    fn slice_methods_via_deref() {
        let mut v: ArrayVec<i32, 8> = ArrayVec::default();
        for x in [5, -1, 3, 9] {
            v.push(x).unwrap();
        }
        assert!(v.contains(&3));
        assert_eq!(v.iter().sum::<i32>(), 16);
        v.sort_unstable();
        assert_eq!(&v[..], &[-1, 3, 5, 9]);
        v[0] = 100;
        assert_eq!(v.first(), Some(&100));
        v.clear();
        assert!(v.is_empty());
    }

    #[test]
    fn equality_ignores_stale_slots() {
        let mut a: ArrayVec<u8, 4> = ArrayVec::new();
        let mut b: ArrayVec<u8, 4> = ArrayVec::new();
        a.push(1).unwrap();
        a.push(2).unwrap();
        a.pop();
        b.push(1).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn neighbors_match_vec_version_everywhere() {
        let (w, h) = (5, 4);
        for y in 0..h {
            for x in 0..w {
                assert_eq!(&*neighbors4(x, y, w, h), &neighbors4_vec(x, y, w, h)[..]);
            }
        }
        assert_eq!(&*neighbors4(0, 0, 1, 1), &[] as &[usize]);
        assert_eq!(&*neighbors4(2, 1, 5, 4), &[2, 12, 6, 8]);
    }

    #[test]
    fn neighbors_never_allocate() {
        let (total, allocs) = count_allocs(|| {
            let mut total = 0;
            for y in 0..50 {
                for x in 0..50 {
                    total += neighbors4(x, y, 50, 50).len();
                }
            }
            total
        });
        assert_eq!(total, 4 * 50 * 50 - 4 * 50);
        assert_eq!(allocs, 0);
    }

    #[test]
    #[ignore]
    fn bench_neighbors() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        let (w, h) = black_box((300usize, 300usize));
        bench("ex05 neighbors4_vec", 30, || {
            let mut t = 0;
            for y in 0..h {
                for x in 0..w {
                    t += neighbors4_vec(x, y, w, h).iter().sum::<usize>();
                }
            }
            t
        });
        bench("ex05 neighbors4 (ArrayVec)", 30, || {
            let mut t = 0;
            for y in 0..h {
                for x in 0..w {
                    t += neighbors4(x, y, w, h).iter().sum::<usize>();
                }
            }
            t
        });
    }
}
