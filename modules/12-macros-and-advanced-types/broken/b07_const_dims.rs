// Make it compile: multiplying matrices whose dimensions are checked by the type system.
// Run: rustc --edition 2024 --crate-type lib broken/b07_const_dims.rs
// Expected error: E0308 (mismatched types: expected `3`, found `2`; expected `&Matrix<3, _>`)
// Goal: the library is correct. Fix `demo` so the product is mathematically valid and returns
// a 2x2 matrix (hint: you have a `transpose`).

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
    a.mul(&a)
}
