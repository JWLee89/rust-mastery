//! # ex11 — Many mutable borrows, safely: `split_at_mut` & friends ★★★
//!
//! **Goal:** get *several* `&mut` into one slice at the same time without `unsafe`
//! and without `clone`. The borrow checker tracks borrows of a slice as a whole
//! (indices are runtime values), so `(&mut v[i], &mut v[j])` is E0499. You must
//! prove disjointness through an API.
//!
//! ```text
//!   v = [ a  b  c | d  e ]        v.split_at_mut(3)
//!         \_____/   \__/
//!         left      right         two &mut [T] that cannot overlap
//! ```
//!
//! **Concepts:** `split_at_mut`, `split_first_mut`, `as_chunks_mut`, `iter_mut`,
//! returning `Option<(&mut T, &mut T)>`, why std's `get_disjoint_mut` exists.
//!
//! **Hints:**
//! 1. `get_two_mut(i, j)` with `i < j`: `let (left, right) = xs.split_at_mut(j);`
//!    then `&mut left[i]` and `&mut right[0]`. Handle `i > j` by swapping the roles,
//!    and `i == j` / out-of-bounds by returning `None`.
//! 2. `swap_halves` for odd length leaves the middle element in place.
//! 3. `prefix_sums`: keep a running total; or use `split_at_mut(i)` to read
//!    `left.last()` while writing `right[0]` (try both!).
//!
//! Run: `cargo test -p m02-exercises ex11`

/// Two distinct mutable references into `xs`, in the order `(xs[i], xs[j])`.
/// `None` if `i == j` or either index is out of bounds.
pub fn get_two_mut<T>(xs: &mut [T], i: usize, j: usize) -> Option<(&mut T, &mut T)> {
    if i == j || i >= xs.len() || j >= xs.len() {
        return None;
    }
    if i < j {
        let (left, right) = xs.split_at_mut(j);
        Some((&mut left[i], &mut right[0]))
    } else {
        let (left, right) = xs.split_at_mut(i);
        Some((&mut right[0], &mut left[j]))
    }
    // std alternative (Rust 1.86+): `xs.get_disjoint_mut([i, j]).ok()` returning an array.
}

/// Move `amount` from `accounts[from]` to `accounts[to]` if funds allow. Returns success.
/// Uses `get_two_mut` — this is the "bank transfer" problem that clone-happy code
/// gets wrong (mutating a copy instead of the real account).
pub fn transfer(accounts: &mut [u64], from: usize, to: usize, amount: u64) -> bool {
    let Some((src, dst)) = get_two_mut(accounts, from, to) else {
        return false;
    };
    if *src < amount {
        return false;
    }
    *src -= amount;
    *dst += amount;
    true
}

/// Swap the first half with the second half: `[1,2,3,4,5]` -> `[4,5,3,1,2]`.
/// The middle element of an odd-length slice stays put.
pub fn swap_halves<T>(xs: &mut [T]) {
    let half = xs.len() / 2;
    let (left, right) = xs.split_at_mut(half);
    // `right` may be one longer than `left` (odd length). Its tail of length `half`
    // is the second half; its first element (if any extra) is the middle.
    let tail_start = right.len() - half;
    left.swap_with_slice(&mut right[tail_start..]);
}

/// Swap every adjacent pair: `[1,2,3,4,5]` -> `[2,1,4,3,5]`.
pub fn swap_pairs<T>(xs: &mut [T]) {
    // `as_chunks_mut::<2>()` reinterprets the slice as `&mut [[T; 2]]` plus a remainder
    // (Rust 1.88+). Each `pair` is a disjoint `&mut [T; 2]`; the array length is known
    // at compile time, so `swap(0, 1)` needs no bounds check. A trailing odd element
    // lands in the remainder (`.1`) and is untouched. (`chunks_exact_mut(2)` also works;
    // clippy `chunks_exact_to_as_chunks` suggests this form.)
    for pair in xs.as_chunks_mut::<2>().0 {
        pair.swap(0, 1);
    }
}

/// Replace each element with the sum of itself and all previous elements, in place.
pub fn prefix_sums(xs: &mut [i64]) {
    for i in 1..xs.len() {
        // Borrow-checker-friendly: the shared read of `left` and the mutable write
        // to `right` come from one split, so they are provably disjoint.
        let (left, right) = xs.split_at_mut(i);
        right[0] += left[i - 1];
    }
    // Simpler alternative: `let mut acc = 0; for x in xs { acc += *x; *x = acc; }`
    // (`xs[i] += xs[i - 1]` also compiles: the RHS is evaluated to a value first.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_mut_in_either_order() {
        let mut v = [10, 20, 30, 40];
        {
            let (a, b) = get_two_mut(&mut v, 0, 3).unwrap();
            std::mem::swap(a, b);
        }
        assert_eq!(v, [40, 20, 30, 10]);
        {
            let (a, b) = get_two_mut(&mut v, 2, 1).unwrap();
            assert_eq!((*a, *b), (30, 20));
            *a += 1;
            *b += 2;
        }
        assert_eq!(v, [40, 22, 31, 10]);
    }

    #[test]
    fn two_mut_rejects_bad_indices() {
        let mut v = [1, 2, 3];
        assert!(get_two_mut(&mut v, 1, 1).is_none());
        assert!(get_two_mut(&mut v, 0, 3).is_none());
        assert!(get_two_mut(&mut v, 5, 0).is_none());
        let mut e: [u8; 0] = [];
        assert!(get_two_mut(&mut e, 0, 1).is_none());
    }

    #[test]
    fn two_mut_works_with_strings() {
        let mut v = vec![String::from("a"), String::from("b")];
        let (x, y) = get_two_mut(&mut v, 0, 1).unwrap();
        x.push_str(y); // read one while mutating the other
        assert_eq!(v, ["ab", "b"]);
    }

    #[test]
    fn transfers() {
        let mut acc = [100, 50, 0];
        assert!(transfer(&mut acc, 0, 2, 30));
        assert_eq!(acc, [70, 50, 30]);
        assert!(!transfer(&mut acc, 1, 0, 51), "insufficient funds");
        assert_eq!(acc, [70, 50, 30]);
        assert!(!transfer(&mut acc, 1, 1, 1), "same account");
        assert!(!transfer(&mut acc, 0, 9, 1), "bad index");
        assert!(transfer(&mut acc, 2, 1, 30));
        assert_eq!(acc, [70, 80, 0]);
    }

    #[test]
    fn halves() {
        let mut odd = [1, 2, 3, 4, 5];
        swap_halves(&mut odd);
        assert_eq!(odd, [4, 5, 3, 1, 2]);
        let mut even = [1, 2, 3, 4];
        swap_halves(&mut even);
        assert_eq!(even, [3, 4, 1, 2]);
        let mut one = [9];
        swap_halves(&mut one);
        assert_eq!(one, [9]);
        let mut none: [i32; 0] = [];
        swap_halves(&mut none);
    }

    #[test]
    fn pairs() {
        let mut v = [1, 2, 3, 4, 5];
        swap_pairs(&mut v);
        assert_eq!(v, [2, 1, 4, 3, 5]);
        let mut s = ["x", "y"];
        swap_pairs(&mut s);
        assert_eq!(s, ["y", "x"]);
        let mut e: [u8; 0] = [];
        swap_pairs(&mut e);
    }

    #[test]
    fn prefix() {
        let mut v = [1, 2, 3, 4];
        prefix_sums(&mut v);
        assert_eq!(v, [1, 3, 6, 10]);
        let mut n = [-5, 5, -5];
        prefix_sums(&mut n);
        assert_eq!(n, [-5, 0, -5]);
        let mut e: [i64; 0] = [];
        prefix_sums(&mut e);
    }
}
