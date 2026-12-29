//! b07 — E0308: expected `3`, found `2`.
//!
//! **Why it fails:** `mul` requires the right-hand side to be `Matrix<C, K>`: its row count must
//! equal our column count. `a` is 2x3, so `a.mul(&a)` asks for a `Matrix<3, K>` but gets a
//! `Matrix<2, 3>`. The dimension check happened at compile time, at zero runtime cost.
//!
//! **Fix:** multiply by the transpose (3x2): (2x3) * (3x2) = 2x2.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix<const R: usize, const C: usize>(pub [[i32; C]; R]);

impl<const R: usize, const C: usize> Matrix<R, C> {
    pub fn mul<const K: usize>(&self, rhs: &Matrix<C, K>) -> Matrix<R, K> {
        let mut out = [[0; K]; R];
        for (i, row) in out.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..C).map(|k| self.0[i][k] * rhs.0[k][j]).sum();
            }
        }
        Matrix(out)
    }
    pub fn transpose(&self) -> Matrix<C, R> {
        let mut out = [[0; R]; C];
        for (i, row) in self.0.iter().enumerate() {
            for (j, &v) in row.iter().enumerate() {
                out[j][i] = v;
            }
        }
        Matrix(out)
    }
}

pub fn demo() -> Matrix<2, 2> {
    let a = Matrix([[1, 2, 3], [4, 5, 6]]);
    a.mul(&a.transpose())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gram_matrix() {
        assert_eq!(demo(), Matrix([[14, 32], [32, 77]]));
    }
}
