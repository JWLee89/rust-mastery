//! # ex03: `split_at_mut` and friends, by hand ★★
//!
//! **Goal:** implement the classic "the borrow checker can't see it, but it's sound"
//! functions from std, using raw pointers and `slice::from_raw_parts_mut`.
//!
//! **Concepts:** why `(&mut v[..mid], &mut v[mid..])` is rejected (E0499), building
//! disjoint `&mut` slices from one raw pointer, bounds checks as *safety preconditions*,
//! `assert!` before `unsafe`, const generics.
//!
//! **Hints (progressive):**
//! 1. Get `let p = s.as_mut_ptr();` once, then build both halves from `p` and `p.add(mid)`.
//!    Don't re-borrow `s` after taking `p`; that would invalidate `p` under the aliasing model.
//! 2. The `assert!(mid <= len)` is what makes the function *safe*. Without it, a caller
//!    could produce out-of-bounds slices from safe code. Unsound.
//! 3. For `get_many_mut`, check *every* index is in bounds and *every pair* is distinct
//!    before creating any reference. Then build the array with `array::from_fn` or `map`.
//!
//! Run: `cargo test -p m11-exercises ex03`

use std::slice;

/// Same contract as `<[T]>::split_at_mut`: panics if `mid > s.len()`.
pub fn my_split_at_mut<T>(s: &mut [T], mid: usize) -> (&mut [T], &mut [T]) {
    todo!()
}

/// Same contract as `<[T]>::split_first_mut`.
pub fn my_split_first_mut<T>(s: &mut [T]) -> Option<(&mut T, &mut [T])> {
    todo!()
}

/// Return mutable references to `N` *distinct*, in-bounds indices, or `None`.
/// (std has `get_disjoint_mut` for this since Rust 1.86.)
pub fn get_many_mut<T, const N: usize>(s: &mut [T], idx: [usize; N]) -> Option<[&mut T; N]> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_middle() {
        let mut v = [1, 2, 3, 4, 5];
        let (a, b) = my_split_at_mut(&mut v, 2);
        assert_eq!(a, [1, 2]);
        assert_eq!(b, [3, 4, 5]);
        a[0] = 10;
        b[0] = 30;
        assert_eq!(v, [10, 2, 30, 4, 5]);
    }

    #[test]
    fn split_edges() {
        let mut v = [1, 2, 3];
        let (a, b) = my_split_at_mut(&mut v, 0);
        assert!(a.is_empty());
        assert_eq!(b.len(), 3);
        let (a, b) = my_split_at_mut(&mut v, 3);
        assert_eq!(a.len(), 3);
        assert!(b.is_empty());
        let mut empty: [u8; 0] = [];
        let (a, b) = my_split_at_mut(&mut empty, 0);
        assert!(a.is_empty() && b.is_empty());
    }

    #[test]
    #[should_panic]
    fn split_past_end_panics() {
        let mut v = [1, 2, 3];
        let _ = my_split_at_mut(&mut v, 4);
    }

    #[test]
    fn split_both_halves_usable_together() {
        let mut v: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        let (left, right) = my_split_at_mut(&mut v, 2);
        std::mem::swap(&mut left[0], &mut right[1]);
        left[1].push('!');
        assert_eq!(v, ["d", "b!", "c", "a"]);
    }

    #[test]
    fn split_first() {
        let mut v = [1, 2, 3];
        let (first, rest) = my_split_first_mut(&mut v).unwrap();
        *first += 100;
        rest[1] = 0;
        assert_eq!(v, [101, 2, 0]);
        let mut one = [7];
        let (f, r) = my_split_first_mut(&mut one).unwrap();
        assert_eq!((*f, r.len()), (7, 0));
        let mut empty: [i32; 0] = [];
        assert!(my_split_first_mut(&mut empty).is_none());
    }

    #[test]
    fn many_mut_ok() {
        let mut v = [0, 1, 2, 3, 4];
        let [a, b, c] = get_many_mut(&mut v, [4, 0, 2]).unwrap();
        std::mem::swap(a, b);
        *c *= 10;
        assert_eq!(v, [4, 1, 20, 3, 0]);
    }

    #[test]
    fn many_mut_rejects_duplicates_and_oob() {
        let mut v = [0, 1, 2];
        assert!(get_many_mut(&mut v, [0, 0]).is_none());
        assert!(get_many_mut(&mut v, [1, 2, 1]).is_none());
        assert!(get_many_mut(&mut v, [0, 3]).is_none());
        assert!(get_many_mut(&mut v, [usize::MAX]).is_none());
    }

    #[test]
    fn many_mut_zero_indices() {
        let mut v = [1];
        let got: Option<[&mut i32; 0]> = get_many_mut(&mut v, []);
        assert!(got.is_some());
    }
}
