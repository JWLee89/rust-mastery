//! # ex17 — Generic matrix with const generics (preview of module 12)
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** `Matrix<T, R, C>` stores `[[T; C]; R]` inline (no heap). Dimensions are part of the
//! type, so multiplying a 2×3 by a 2×3 is a **compile-time** error, and `identity()` only exists for
//! square matrices.
//!
//! **Concepts:** const generic parameters (`const R: usize`), generic numeric bounds built from
//! operator traits (`T: Copy + Default + Add<Output = T> + Mul<Output = T>`), impl blocks that
//! exist only for some shapes (`impl<T, const N: usize> Matrix<T, N, N>`), `Index<(usize, usize)>`,
//! `std::array::from_fn`, `Display` for a generic type, returning a different type
//! (`transpose: Matrix<T, R, C> -> Matrix<T, C, R>`).
//!
//! **Hints (progressive):**
//! 1. `std::array::from_fn(|i| ...)` builds `[X; N]` from an index closure; nest it for 2-D.
//! 2. Multiplication signature:
//!    `impl<T, const R: usize, const K: usize, const C: usize> Mul<Matrix<T, K, C>> for Matrix<T, R, K>`
//!    with `type Output = Matrix<T, R, C>`.
//! 3. A neutral "one" for `identity()`: require `T: From<u8>` and use `T::from(1)`; zero is
//!    `T::default()`.
//! 4. `Display`: rows on separate lines, entries separated by a single space, no trailing newline.
//!
//! **Run:** `cargo test -p m06-exercises ex17`

use std::fmt;
use std::ops::{Add, Index, IndexMut, Mul};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix<T, const R: usize, const C: usize> {
    data: [[T; C]; R],
}

impl<T: Copy + Default, const R: usize, const C: usize> Matrix<T, R, C> {
    pub const ROWS: usize = R;
    pub const COLS: usize = C;

    pub fn new(data: [[T; C]; R]) -> Self {
        Self { data }
    }

    pub fn zero() -> Self {
        Self { data: [[T::default(); C]; R] }
    }

    /// Note the swapped const params in the return type.
    pub fn transpose(&self) -> Matrix<T, C, R> {
        Matrix { data: std::array::from_fn(|i| std::array::from_fn(|j| self.data[j][i])) }
    }

    /// Apply `f` element-wise; may change the element type.
    pub fn map<U, F: FnMut(T) -> U>(&self, mut f: F) -> Matrix<U, R, C> {
        Matrix { data: std::array::from_fn(|i| std::array::from_fn(|j| f(self.data[i][j]))) }
    }

    pub fn row(&self, i: usize) -> &[T; C] {
        &self.data[i]
    }
}

/// Only square matrices get `identity` and `trace`.
impl<T, const N: usize> Matrix<T, N, N>
where
    T: Copy + Default + From<u8> + Add<Output = T>,
{
    pub fn identity() -> Self {
        Self { data: std::array::from_fn(|i| std::array::from_fn(|j| T::from(u8::from(i == j)))) }
    }

    pub fn trace(&self) -> T {
        (0..N).fold(T::default(), |acc, i| acc + self.data[i][i])
    }
}

impl<T, const R: usize, const C: usize> Index<(usize, usize)> for Matrix<T, R, C> {
    type Output = T;
    fn index(&self, (i, j): (usize, usize)) -> &T {
        &self.data[i][j] // array indexing panics on out-of-bounds, as it should
    }
}

impl<T, const R: usize, const C: usize> IndexMut<(usize, usize)> for Matrix<T, R, C> {
    fn index_mut(&mut self, (i, j): (usize, usize)) -> &mut T {
        &mut self.data[i][j]
    }
}

impl<T, const R: usize, const C: usize> Add for Matrix<T, R, C>
where
    T: Copy + Add<Output = T>,
{
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self { data: std::array::from_fn(|i| std::array::from_fn(|j| self.data[i][j] + rhs.data[i][j])) }
    }
}

/// (R×K) · (K×C) = (R×C). The shared `K` is what makes mismatched shapes a type error.
impl<T, const R: usize, const K: usize, const C: usize> Mul<Matrix<T, K, C>> for Matrix<T, R, K>
where
    T: Copy + Default + Add<Output = T> + Mul<Output = T>,
{
    type Output = Matrix<T, R, C>;
    fn mul(self, rhs: Matrix<T, K, C>) -> Matrix<T, R, C> {
        Matrix {
            data: std::array::from_fn(|i| {
                std::array::from_fn(|j| {
                    (0..K).fold(T::default(), |acc, k| acc + self.data[i][k] * rhs.data[k][j])
                })
            }),
        }
    }
}

impl<T: fmt::Display, const R: usize, const C: usize> fmt::Display for Matrix<T, R, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, row) in self.data.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            for (j, x) in row.iter().enumerate() {
                if j > 0 {
                    f.write_str(" ")?;
                }
                // Forward so `{:>3}`-style specs apply per element.
                fmt::Display::fmt(x, f)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type M2 = Matrix<i32, 2, 2>;

    #[test]
    fn construct_index_and_consts() {
        let mut m = Matrix::new([[1, 2, 3], [4, 5, 6]]);
        assert_eq!(m[(0, 2)], 3);
        assert_eq!(m[(1, 0)], 4);
        m[(1, 1)] = 50;
        assert_eq!(m.row(1), &[4, 50, 6]);
        assert_eq!(Matrix::<i32, 2, 3>::ROWS, 2);
        assert_eq!(Matrix::<i32, 2, 3>::COLS, 3);
    }

    #[test]
    #[should_panic(expected = "index out of bounds")]
    fn index_out_of_bounds_panics() {
        let m = M2::zero();
        let _ = m[(2, 0)];
    }

    #[test]
    fn zero_identity_trace() {
        assert_eq!(M2::zero(), Matrix::new([[0, 0], [0, 0]]));
        let i3 = Matrix::<f64, 3, 3>::identity();
        assert_eq!(i3, Matrix::new([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]));
        assert_eq!(i3.trace(), 3.0);
        assert_eq!(Matrix::new([[1, 2], [3, 4]]).trace(), 5);
    }

    #[test]
    fn transpose_changes_type() {
        let m = Matrix::new([[1, 2, 3], [4, 5, 6]]);
        let t: Matrix<i32, 3, 2> = m.transpose();
        assert_eq!(t, Matrix::new([[1, 4], [2, 5], [3, 6]]));
        assert_eq!(t.transpose(), m);
    }

    #[test]
    fn add_elementwise() {
        let a = Matrix::new([[1, 2], [3, 4]]);
        let b = Matrix::new([[10, 20], [30, 40]]);
        assert_eq!(a + b, Matrix::new([[11, 22], [33, 44]]));
    }

    #[test]
    fn multiply_rectangular() {
        let a = Matrix::new([[1, 2, 3], [4, 5, 6]]); // 2x3
        let b = Matrix::new([[7, 8], [9, 10], [11, 12]]); // 3x2
        let c: Matrix<i32, 2, 2> = a * b;
        assert_eq!(c, Matrix::new([[58, 64], [139, 154]]));
        let d: Matrix<i32, 3, 3> = b * a;
        assert_eq!(d[(0, 0)], 39);
    }

    #[test]
    fn identity_is_neutral() {
        let a = Matrix::new([[2.5, -1.0], [0.0, 4.0]]);
        assert_eq!(a * Matrix::identity(), a);
        assert_eq!(Matrix::identity() * a, a);
    }

    #[test]
    fn map_changes_element_type() {
        let m = Matrix::new([[1, 2], [3, 4]]);
        let s: Matrix<String, 2, 2> = m.map(|x| format!("<{x}>"));
        assert_eq!(s[(1, 0)], "<3>");
        let f = m.map(f64::from);
        assert_eq!(f[(1, 1)], 4.0);
    }

    #[test]
    fn display_rows() {
        let m = Matrix::new([[1, 2], [3, 40]]);
        assert_eq!(m.to_string(), "1 2\n3 40");
        assert_eq!(format!("{m:>2}"), " 1  2\n 3 40");
        let row = Matrix::new([[7u8, 8, 9]]);
        assert_eq!(row.to_string(), "7 8 9");
    }
}
