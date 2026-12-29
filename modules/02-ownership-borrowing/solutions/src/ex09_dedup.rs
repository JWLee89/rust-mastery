//! # ex09 — Read/write pointers: dedup, remove, compact in place ★★
//!
//! **Goal:** the "two cursors over one buffer" pattern: a *read* index scans every
//! element, a *write* index marks where the next kept element goes. O(n) time,
//! O(1) extra space, no allocation. Do not use `Vec::dedup` / `Vec::retain`
//! (they implement exactly this — compare with them afterwards).
//!
//! ```text
//!   [1 1 2 2 2 3]       w = write cursor, r = read cursor
//!      w r              xs[r] != xs[w-1] ? copy to xs[w], w += 1
//!   [1 2 3 | 2 2 3]     result: first w elements are the answer
//! ```
//!
//! **Concepts:** working on `&mut [T]` and returning a new logical length (the
//! LeetCode / C style) vs taking `&mut Vec<T>` and calling `truncate` (the Rust
//! style: the type carries its own length), `swap` for non-`Copy` element types.
//!
//! **Hints:**
//! 1. For `i32` slices you can assign `xs[w] = xs[r]` because `i32: Copy`.
//! 2. For generic `T` without `Copy`/`Clone`, use `xs.swap(w, r)`: the "garbage" ends
//!    up after `w` and is then dropped by `truncate`.
//!
//! Run: `cargo test -p m02-exercises ex09`

/// Remove consecutive duplicates from a slice in place. Returns the new logical length;
/// `xs[..len]` holds the result, the rest is unspecified.
pub fn dedup_slice(xs: &mut [i32]) -> usize {
    if xs.is_empty() {
        return 0;
    }
    let mut w = 1;
    for r in 1..xs.len() {
        if xs[r] != xs[w - 1] {
            xs[w] = xs[r]; // i32: Copy, so this is a plain bitwise copy.
            w += 1;
        }
    }
    w
}

/// Same as `dedup_slice`, but on a `Vec` of any `PartialEq` type, shrinking its length.
/// Works for non-`Copy` types like `String` without cloning.
pub fn dedup_vec<T: PartialEq>(v: &mut Vec<T>) {
    if v.is_empty() {
        return;
    }
    let mut w = 1;
    for r in 1..v.len() {
        if v[r] != v[w - 1] {
            // We can't copy a String out of the Vec (E0507); swapping moves both
            // values without duplicating ownership.
            v.swap(w, r);
            w += 1;
        }
    }
    // Drops the leftover elements (and frees their heap buffers).
    v.truncate(w);
}

/// Remove every occurrence of `target`, preserving the order of the rest.
pub fn remove_all<T: PartialEq>(v: &mut Vec<T>, target: &T) {
    let mut w = 0;
    for r in 0..v.len() {
        if v[r] != *target {
            v.swap(w, r);
            w += 1;
        }
    }
    v.truncate(w);
    // Idiomatic one-liner: `v.retain(|x| x != target)`.
}

/// Move all zeros to the end, keeping the relative order of the non-zero elements.
pub fn move_zeros_to_end(xs: &mut [i32]) {
    let mut w = 0;
    for r in 0..xs.len() {
        if xs[r] != 0 {
            xs.swap(w, r);
            w += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_slice_cases() {
        let mut a = [1, 1, 2, 2, 2, 3, 1];
        let n = dedup_slice(&mut a);
        assert_eq!(&a[..n], &[1, 2, 3, 1]);

        let mut e: [i32; 0] = [];
        assert_eq!(dedup_slice(&mut e), 0);

        let mut same = [7; 5];
        let n = dedup_slice(&mut same);
        assert_eq!(&same[..n], &[7]);

        let mut distinct = [1, 2, 3];
        assert_eq!(dedup_slice(&mut distinct), 3);
        assert_eq!(distinct, [1, 2, 3]);
    }

    #[test]
    fn dedup_vec_matches_std() {
        let inputs: [&[i32]; 5] = [&[], &[1], &[1, 1], &[1, 2, 2, 3, 3, 3, 2], &[5, 5, 4, 4, 5]];
        for input in inputs {
            let mut ours = input.to_vec();
            let mut theirs = input.to_vec();
            dedup_vec(&mut ours);
            theirs.dedup();
            assert_eq!(ours, theirs);
        }
    }

    #[test]
    fn dedup_vec_strings_without_clone() {
        let mut v: Vec<String> = ["a", "a", "b", "a", "a"].map(String::from).to_vec();
        let first_ptr = v[0].as_ptr();
        dedup_vec(&mut v);
        assert_eq!(v, ["a", "b", "a"]);
        assert_eq!(v[0].as_ptr(), first_ptr, "kept element must be moved, not cloned");
    }

    #[test]
    fn remove_all_cases() {
        let mut v = vec![3, 1, 3, 3, 2, 3];
        remove_all(&mut v, &3);
        assert_eq!(v, [1, 2]);
        let mut w = vec![1, 2];
        remove_all(&mut w, &9);
        assert_eq!(w, [1, 2]);
        let mut s: Vec<String> = vec!["x".into(), "y".into(), "x".into()];
        remove_all(&mut s, &"x".to_string());
        assert_eq!(s, ["y"]);
    }

    #[test]
    fn zeros_to_end() {
        let mut a = [0, 1, 0, 3, 12];
        move_zeros_to_end(&mut a);
        assert_eq!(a, [1, 3, 12, 0, 0]);
        let mut b = [0, 0];
        move_zeros_to_end(&mut b);
        assert_eq!(b, [0, 0]);
        let mut c = [4, 5];
        move_zeros_to_end(&mut c);
        assert_eq!(c, [4, 5]);
    }
}
