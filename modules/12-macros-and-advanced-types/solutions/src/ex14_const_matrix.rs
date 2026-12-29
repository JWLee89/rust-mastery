//! # ex14 — `Matrix<R, C>`: const generics with dimensions checked by the type system
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** a stack-allocated `i64` matrix whose dimensions are **const generic parameters**.
//! Multiplying a `Matrix<2, 3>` by a `Matrix<2, 3>` must not compile; `Matrix<2, 3> *
//! Matrix<3, 4>` must produce a `Matrix<2, 4>`.
//!
//! Implement:
//! * `new([[i64; C]; R])`, `zero()`, `from_fn(|r, c| ...)`, `get(r, c)`, `row(r) -> [i64; C]`,
//!   `col(c) -> [i64; R]`, `transpose() -> Matrix<C, R>`, `map(f)`.
//! * `Matrix::<R, C>::ELEMS` = `R * C` (an associated const computed from const parameters).
//! * `try_from_slice(&[i64]) -> Option<Self>`: row-major, `None` unless `len == R * C`
//!   (the bridge from runtime-sized data to compile-time-sized types).
//! * `impl Mul<Matrix<C, K>> for Matrix<R, C>` with `Output = Matrix<R, K>`, plus `Add`.
//! * Square matrices only (`impl<const N: usize> Matrix<N, N>`): `identity()`, `trace()`,
//!   `pow(e)` by repeated squaring.
//! * Free function `dot<const N: usize>(&[i64; N], &[i64; N]) -> i64`: equal lengths are
//!   guaranteed by the signature.
//!
//! **Concepts:** `const N: usize` parameters, `[T; N]` in generic code, `std::array::from_fn`,
//! inference of const arguments from array literals, impl blocks specialized for `N × N`,
//! associated consts from const params, why `generic_const_exprs` (e.g. `[T; R * C]` as a field
//! type) is still unstable and how to avoid needing it.
//!
//! **Hints (progressive):**
//! 1. `pub struct Matrix<const R: usize, const C: usize> { data: [[i64; C]; R] }`; derive
//!    `Clone, Copy, Debug, PartialEq, Eq` (arrays of any length implement them).
//! 2. `from_fn`: `Matrix { data: std::array::from_fn(|r| std::array::from_fn(|c| f(r, c))) }`.
//! 3. `Mul`: `impl<const R: usize, const C: usize, const K: usize> Mul<Matrix<C, K>> for Matrix<R, C>`.
//!    Entry `(i, j)` = `dot(&self.row(i), &rhs.col(j))`.
//! 4. `pow`: start from `identity()`, square the base, multiply the result when the low bit is 1.
//!
//! **Run:** `cargo test -p m12-exercises ex14`

use std::ops::{Add, Mul};

/// An `R × C` matrix of `i64`, stored inline (no heap): `size_of == R * C * 8`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Matrix<const R: usize, const C: usize> {
    data: [[i64; C]; R],
}

impl<const R: usize, const C: usize> Matrix<R, C> {
    /// Number of elements, computed at compile time for each `(R, C)` instantiation.
    pub const ELEMS: usize = R * C;

    pub const fn new(data: [[i64; C]; R]) -> Self {
        Matrix { data }
    }

    pub const fn zero() -> Self {
        Matrix { data: [[0; C]; R] }
    }

    /// Builds each entry from its `(row, col)`. `array::from_fn` initializes in place, no
    /// `Default`/`Copy` requirement and no temporary zero-fill.
    pub fn from_fn(mut f: impl FnMut(usize, usize) -> i64) -> Self {
        Matrix {
            data: std::array::from_fn(|r| std::array::from_fn(|c| f(r, c))),
        }
    }

    /// Row-major from a runtime slice. The only place a runtime length check is needed.
    pub fn try_from_slice(xs: &[i64]) -> Option<Self> {
        if xs.len() != Self::ELEMS {
            return None;
        }
        Some(Self::from_fn(|r, c| xs[r * C + c]))
    }

    /// Panics if out of bounds, like slice indexing.
    pub fn get(&self, r: usize, c: usize) -> i64 {
        self.data[r][c]
    }

    pub fn row(&self, r: usize) -> [i64; C] {
        self.data[r]
    }

    pub fn col(&self, c: usize) -> [i64; R] {
        std::array::from_fn(|r| self.data[r][c])
    }

    /// The return type swaps the parameters: the compiler tracks the shape for us.
    pub fn transpose(&self) -> Matrix<C, R> {
        Matrix::from_fn(|r, c| self.data[c][r])
    }

    pub fn map(&self, mut f: impl FnMut(i64) -> i64) -> Self {
        Matrix {
            data: self.data.map(|row| row.map(&mut f)),
        }
    }
}

/// Dot product of two equal-length arrays. Mismatched lengths are a compile error.
pub fn dot<const N: usize>(a: &[i64; N], b: &[i64; N]) -> i64 {
    // Fixed-length zip: the compiler knows N, so it can fully unroll/vectorize and elide bounds
    // checks.
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

impl<const R: usize, const C: usize, const K: usize> Mul<Matrix<C, K>> for Matrix<R, C> {
    type Output = Matrix<R, K>;
    fn mul(self, rhs: Matrix<C, K>) -> Matrix<R, K> {
        // The inner dimension `C` appears in both operand types: that single shared parameter is
        // the whole "dimension check". No runtime assert exists because none is needed.
        Matrix::from_fn(|i, j| dot(&self.row(i), &rhs.col(j)))
    }
}

impl<const R: usize, const C: usize> Add for Matrix<R, C> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Matrix::from_fn(|r, c| self.data[r][c] + rhs.data[r][c])
    }
}

impl<const N: usize> Matrix<N, N> {
    pub fn identity() -> Self {
        Matrix::from_fn(|r, c| i64::from(r == c))
    }

    pub fn trace(&self) -> i64 {
        (0..N).map(|i| self.data[i][i]).sum()
    }

    /// `self^e` by binary exponentiation: O(log e) multiplications. `pow(0)` is the identity.
    pub fn pow(self, mut e: u32) -> Self {
        let mut result = Self::identity();
        let mut base = self;
        while e > 0 {
            if e & 1 == 1 {
                result = result * base;
            }
            e >>= 1;
            // Square only if another bit remains: an unconditional final squaring would compute
            // a power we never use, and could overflow even though the result fits.
            if e > 0 {
                base = base * base;
            }
        }
        result
    }
}

// Alternative approaches: a heap `Vec<f64>` + runtime `rows`/`cols` (what `ndarray`/`nalgebra`'s
// dynamic matrices do) supports sizes known only at runtime, at the price of runtime shape checks
// and an allocation. `nalgebra` offers both, with const-generic `SMatrix<T, R, C>` for small sizes.

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn construction_and_access() {
        let m = Matrix::new([[1, 2, 3], [4, 5, 6]]); // R = 2, C = 3 inferred
        assert_eq!(m.get(1, 2), 6);
        assert_eq!(m.row(0), [1, 2, 3]);
        assert_eq!(m.col(1), [2, 5]);
        assert_eq!(Matrix::<2, 3>::ELEMS, 6);
        assert_eq!(Matrix::<2, 2>::zero(), Matrix::new([[0, 0], [0, 0]]));
    }

    #[test]
    fn stored_inline() {
        assert_eq!(size_of::<Matrix<3, 4>>(), 3 * 4 * 8);
        assert_eq!(size_of::<Matrix<0, 5>>(), 0);
    }

    #[test]
    fn from_fn_and_map() {
        let m = Matrix::<2, 3>::from_fn(|r, c| (r * 10 + c) as i64);
        assert_eq!(m, Matrix::new([[0, 1, 2], [10, 11, 12]]));
        assert_eq!(m.map(|x| x * 2).row(1), [20, 22, 24]);
    }

    #[test]
    fn from_slice_checks_length() {
        let m = Matrix::<2, 2>::try_from_slice(&[1, 2, 3, 4]).unwrap();
        assert_eq!(m, Matrix::new([[1, 2], [3, 4]]));
        assert_eq!(Matrix::<2, 2>::try_from_slice(&[1, 2, 3]), None);
        assert_eq!(Matrix::<2, 2>::try_from_slice(&[1, 2, 3, 4, 5]), None);
    }

    #[test]
    fn transpose_changes_type() {
        let m = Matrix::new([[1, 2, 3], [4, 5, 6]]);
        let t: Matrix<3, 2> = m.transpose();
        assert_eq!(t, Matrix::new([[1, 4], [2, 5], [3, 6]]));
        assert_eq!(t.transpose(), m);
    }

    #[test]
    fn multiplication_dimensions() {
        let a = Matrix::new([[1, 2, 3], [4, 5, 6]]); // 2x3
        let b = Matrix::new([[7, 8], [9, 10], [11, 12]]); // 3x2
        let ab: Matrix<2, 2> = a * b;
        assert_eq!(ab, Matrix::new([[58, 64], [139, 154]]));
        let ba: Matrix<3, 3> = b * a;
        assert_eq!(ba.trace(), 39 + 68 + 105);
        // a * a  does not compile: expected `Matrix<3, _>`, found `Matrix<2, 3>`.
        let ata: Matrix<3, 3> = a.transpose() * a;
        assert_eq!(ata.get(0, 0), 1 + 16);
    }

    #[test]
    fn vector_as_matrix() {
        let m = Matrix::new([[2, 0], [0, 3]]);
        let v = Matrix::new([[5], [7]]); // column vector 2x1
        assert_eq!(m * v, Matrix::new([[10], [21]]));
    }

    #[test]
    fn identity_trace_add() {
        let i3 = Matrix::<3, 3>::identity();
        assert_eq!(i3.trace(), 3);
        let m = Matrix::new([[1, 2], [3, 4]]);
        assert_eq!(m * Matrix::identity(), m);
        assert_eq!(m + m, m.map(|x| 2 * x));
    }

    #[test]
    fn fibonacci_via_pow() {
        let fib = Matrix::new([[1, 1], [1, 0]]);
        assert_eq!(fib.pow(0), Matrix::identity());
        assert_eq!(fib.pow(1), fib);
        assert_eq!(fib.pow(10).get(0, 1), 55);
        assert_eq!(fib.pow(90).get(0, 1), 2_880_067_194_370_816_120);
    }

    #[test]
    fn dot_product() {
        assert_eq!(dot(&[1, 2, 3], &[4, 5, 6]), 32);
        assert_eq!(dot::<0>(&[], &[]), 0);
    }
}
