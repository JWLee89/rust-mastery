//! # Exercise 14 — Fixed-size arrays `[T; N]` (★★)
//!
//! **Goal:** manipulate stack arrays by value and in place. Arrays are `Copy` when `T: Copy`,
//! their length is part of their type, and indexing is bounds-checked.
//!
//! **Concepts:** `[expr; N]` repeat syntax, arrays passed/returned by value, `&mut [T; N]`,
//! `.swap(i, j)`, `for x in arr` (by value) vs `for x in &arr`, nested arrays `[[T; C]; R]`,
//! const generics `<const N: usize>` (preview), `% N` for wrap-around indices.
//!
//! **Hints (progressive):**
//! 1. `reverse_in_place`: two indices walking toward each other, `arr.swap(i, j)`.
//! 2. `rotate_left`: element at index `i` of the result is `arr[(i + k) % N]`. Handle `N == 0`.
//! 3. Kadane's algorithm: `best_ending_here = max(x, best_ending_here + x)`.
//!
//! **Run:** `cargo test -p m01-exercises ex14`

/// Reverse an array in place (don't call `.reverse()`).
pub fn reverse_in_place<const N: usize>(arr: &mut [i32; N]) {
    todo!()
}

/// Return a copy rotated left by `k` positions: `rotate_left([1,2,3,4,5], 2) == [3,4,5,1,2]`.
/// `k` may exceed `N`.
pub fn rotate_left<const N: usize>(arr: [i32; N], k: usize) -> [i32; N] {
    todo!()
}

/// Running (prefix) sums: `out[i] = arr[0] + ... + arr[i]`, computed in `i64` so it cannot overflow.
pub fn prefix_sums<const N: usize>(arr: [i32; N]) -> [i64; N] {
    todo!()
}

/// Transpose an R×C matrix into C×R.
pub fn transpose<const R: usize, const C: usize>(m: [[i32; C]; R]) -> [[i32; R]; C] {
    todo!()
}

/// Maximum sum of a non-empty contiguous subarray (Kadane). `None` for an empty array.
pub fn max_subarray_sum<const N: usize>(arr: [i32; N]) -> Option<i64> {
    todo!()
}

/// Second-largest *distinct* value, or `None` if fewer than two distinct values exist.
pub fn second_largest<const N: usize>(arr: [i32; N]) -> Option<i32> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex14_arrays_are_copy() {
        // Not an exercise: a demonstration that assignment copies the whole array.
        let a = [1, 2, 3];
        let mut b = a;
        b[0] = 100;
        assert_eq!(a, [1, 2, 3]);
        assert_eq!(b, [100, 2, 3]);
    }

    #[test]
    fn ex14_reverse_in_place() {
        let mut a = [1, 2, 3, 4, 5];
        reverse_in_place(&mut a);
        assert_eq!(a, [5, 4, 3, 2, 1]);
        let mut b = [1, 2, 3, 4];
        reverse_in_place(&mut b);
        assert_eq!(b, [4, 3, 2, 1]);
        let mut c: [i32; 0] = [];
        reverse_in_place(&mut c);
        assert_eq!(c, []);
        let mut d = [7];
        reverse_in_place(&mut d);
        assert_eq!(d, [7]);
    }

    #[test]
    fn ex14_rotate_left() {
        assert_eq!(rotate_left([1, 2, 3, 4, 5], 0), [1, 2, 3, 4, 5]);
        assert_eq!(rotate_left([1, 2, 3, 4, 5], 2), [3, 4, 5, 1, 2]);
        assert_eq!(rotate_left([1, 2, 3, 4, 5], 5), [1, 2, 3, 4, 5]);
        assert_eq!(rotate_left([1, 2, 3, 4, 5], 7), [3, 4, 5, 1, 2]);
        assert_eq!(
            rotate_left([1, 2, 3], usize::MAX),
            [1, 2, 3],
            "usize::MAX % 3 == 0, no overflow"
        );
        assert_eq!(rotate_left([], 3), []);
    }

    #[test]
    fn ex14_prefix_sums() {
        assert_eq!(prefix_sums([1, 2, 3, 4]), [1, 3, 6, 10]);
        assert_eq!(prefix_sums([]), []);
        assert_eq!(
            prefix_sums([i32::MAX, i32::MAX]),
            [2_147_483_647, 4_294_967_294]
        );
        assert_eq!(prefix_sums([-5, 5, -5]), [-5, 0, -5]);
    }

    #[test]
    fn ex14_transpose() {
        assert_eq!(transpose([[1, 2, 3], [4, 5, 6]]), [[1, 4], [2, 5], [3, 6]]);
        assert_eq!(transpose([[1]]), [[1]]);
        let m = [[1, 2], [3, 4]];
        assert_eq!(transpose(transpose(m)), m);
    }

    #[test]
    fn ex14_max_subarray_sum() {
        assert_eq!(max_subarray_sum([]), None);
        assert_eq!(max_subarray_sum([-2, 1, -3, 4, -1, 2, 1, -5, 4]), Some(6));
        assert_eq!(
            max_subarray_sum([-3, -1, -2]),
            Some(-1),
            "all negative: best single element"
        );
        assert_eq!(max_subarray_sum([i32::MAX, i32::MAX]), Some(4_294_967_294));
        assert_eq!(max_subarray_sum([5]), Some(5));
    }

    #[test]
    fn ex14_second_largest() {
        assert_eq!(second_largest([]), None);
        assert_eq!(second_largest([1]), None);
        assert_eq!(second_largest([3, 3, 3]), None);
        assert_eq!(second_largest([1, 2]), Some(1));
        assert_eq!(second_largest([5, 1, 5, 4]), Some(4));
        assert_eq!(second_largest([i32::MIN, i32::MAX]), Some(i32::MIN));
        assert_eq!(second_largest([2, 9, 7, 9, 8]), Some(8));
    }
}
