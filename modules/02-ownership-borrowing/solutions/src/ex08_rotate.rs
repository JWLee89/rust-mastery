//! # ex08 — Rotate a slice in place ★★
//!
//! **Goal:** rotate with O(1) extra memory using the three-reversal trick, working
//! on `&mut [T]` sub-slices. Do **not** call `slice::rotate_left/right` (the tests
//! compare against them).
//!
//! ```text
//! rotate_left by k=2:   [a b | c d e]
//! reverse(0..k):        [b a | c d e]
//! reverse(k..):         [b a | e d c]
//! reverse(all):         [c d e a b]
//! ```
//!
//! **Concepts:** `&mut [T]` windows via range indexing (each is a reborrow),
//! `split_at_mut`, generic over any `T` (no `Clone`/`Copy` needed — we only *swap*),
//! `k % len` normalization, empty-slice edge case.
//!
//! **Hints:**
//! 1. Normalize `k` first; guard `len == 0` to avoid `% 0` (a panic).
//! 2. `let (a, b) = xs.split_at_mut(k); a.reverse(); b.reverse(); xs.reverse();`
//!    — note `a`/`b` must be dead before `xs.reverse()` (NLL handles this).
//! 3. Bonus `rotate_by_cycles`: juggling algorithm with `gcd(len, k)` cycles, each
//!    element moved exactly once. Use `swap` along each cycle.
//!
//! Run: `cargo test -p m02-exercises ex08`

/// Rotate left by `k` (element at index `k` becomes the first).
pub fn rotate_left<T>(xs: &mut [T], k: usize) {
    if xs.is_empty() {
        return;
    }
    let k = k % xs.len();
    let (a, b) = xs.split_at_mut(k);
    a.reverse();
    b.reverse();
    // `a` and `b` are no longer used, so their borrows of `xs` have ended (NLL).
    xs.reverse();
}

/// Rotate right by `k` (last `k` elements move to the front).
pub fn rotate_right<T>(xs: &mut [T], k: usize) {
    if xs.is_empty() {
        return;
    }
    let len = xs.len();
    // Right by k == left by len - k (mod len).
    rotate_left(xs, len - k % len);
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Rotate left by `k` using cycle-following ("juggling"). Same result as `rotate_left`.
pub fn rotate_by_cycles<T>(xs: &mut [T], k: usize) {
    let n = xs.len();
    if n == 0 {
        return;
    }
    let k = k % n;
    if k == 0 {
        return;
    }
    // There are gcd(n, k) independent cycles. Within a cycle starting at `start`,
    // position i must receive the element from (i + k) % n. Swapping the cycle's
    // "hole" forward carries the original start element to its final place.
    for start in 0..gcd(n, k) {
        let mut i = start;
        loop {
            let j = (i + k) % n;
            if j == start {
                break;
            }
            xs.swap(i, j);
            i = j;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_left(input: &[i32], k: usize) {
        let mut expected = input.to_vec();
        if !expected.is_empty() {
            expected.rotate_left(k % input.len());
        }
        let mut a = input.to_vec();
        rotate_left(&mut a, k);
        assert_eq!(a, expected, "rotate_left({input:?}, {k})");
        let mut b = input.to_vec();
        rotate_by_cycles(&mut b, k);
        assert_eq!(b, expected, "rotate_by_cycles({input:?}, {k})");
    }

    #[test]
    fn left_small_cases() {
        check_left(&[1, 2, 3, 4, 5], 2);
        check_left(&[1, 2, 3, 4, 5], 0);
        check_left(&[1, 2, 3, 4, 5], 5);
        check_left(&[1, 2, 3, 4, 5], 7);
        check_left(&[1], 3);
        check_left(&[], 3);
    }

    #[test]
    fn left_exhaustive_up_to_len_12() {
        for len in 0..=12 {
            let v: Vec<i32> = (0..len).collect();
            for k in 0..=2 * len as usize + 1 {
                check_left(&v, k);
            }
        }
    }

    #[test]
    fn right_matches_std() {
        for len in 1..=9 {
            for k in 0..20 {
                let mut a: Vec<i32> = (0..len).collect();
                let mut e = a.clone();
                e.rotate_right(k % len as usize);
                rotate_right(&mut a, k);
                assert_eq!(a, e);
            }
        }
        let mut empty: Vec<i32> = vec![];
        rotate_right(&mut empty, 4);
    }

    #[test]
    fn works_for_non_copy_types() {
        let mut v: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        rotate_left(&mut v, 1);
        assert_eq!(v, ["b", "c", "d", "a"]);
        rotate_by_cycles(&mut v, 2);
        assert_eq!(v, ["d", "a", "b", "c"]);
    }

    #[test]
    fn rotates_sub_slice_only() {
        let mut v = [0, 1, 2, 3, 4, 5];
        rotate_left(&mut v[1..5], 1);
        assert_eq!(v, [0, 2, 3, 4, 1, 5]);
    }
}
