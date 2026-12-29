//! # ex03 — Operator overloading on `Vector2`
//!
//! **Difficulty:** ★★
//!
//! **Goal:** Make `Vector2` feel like a built-in numeric type: `a + b`, `a - b`, `-a`, `a * 2.0`,
//! `2.0 * a` (scalar on the *left*!), `a += b`, `a[0]`, `a[1] = 5.0`, and
//! `vec_of_vectors.iter().sum()`.
//!
//! **Concepts:** `std::ops::{Add, Sub, Neg, Mul, AddAssign, Index, IndexMut}`, associated type
//! `Output`, implementing a foreign trait for a foreign type *with a local type parameter*
//! (`impl Mul<Vector2> for f64` is allowed by the orphan rule), `Copy` types and by-value operators,
//! `std::iter::Sum`.
//!
//! **Hints (progressive):**
//! 1. `a + b` desugars to `Add::add(a, b)`. Because `Vector2: Copy`, taking `self` by value is free.
//! 2. `2.0 * v` is `Mul::<Vector2>::mul(2.0_f64, v)`, so you need `impl Mul<Vector2> for f64`.
//! 3. `Index<usize>` must return a *reference* (`&f64`); panic on out-of-range like slices do.
//! 4. `Sum` has one method: `fn sum<I: Iterator<Item = Self>>(iter: I) -> Self`. Use `fold`.
//!    Implement it for both `Vector2` and `&'a Vector2` so `.iter().sum()` works.
//!
//! **Run:** `cargo test -p m06-exercises ex03`

use std::iter::Sum;
use std::ops::{Add, AddAssign, Index, IndexMut, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vector2 {
    pub x: f64,
    pub y: f64,
}

impl Vector2 {
    pub const ZERO: Vector2 = Vector2 { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    pub fn length(self) -> f64 {
        // `hypot` avoids intermediate overflow/underflow compared to `sqrt(x*x + y*y)`.
        self.x.hypot(self.y)
    }
}

impl Add for Vector2 {
    // `Output` is an associated type: for a given `(Self, Rhs)` pair there is exactly one result type.
    type Output = Vector2;
    fn add(self, rhs: Self) -> Self::Output {
        Vector2::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl Sub for Vector2 {
    type Output = Vector2;
    fn sub(self, rhs: Self) -> Self::Output {
        Vector2::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl Neg for Vector2 {
    type Output = Vector2;
    fn neg(self) -> Self::Output {
        Vector2::new(-self.x, -self.y)
    }
}

/// `v * k`
impl Mul<f64> for Vector2 {
    type Output = Vector2;
    fn mul(self, k: f64) -> Self::Output {
        Vector2::new(self.x * k, self.y * k)
    }
}

/// `k * v` — the *left* operand decides which impl is used, so this impl lives on `f64`.
/// Orphan rule: `Mul` and `f64` are both foreign, but the type parameter `Vector2` is local,
/// which makes the impl legal.
impl Mul<Vector2> for f64 {
    type Output = Vector2;
    fn mul(self, v: Vector2) -> Self::Output {
        v * self // reuse the other impl: one source of truth
    }
}

impl AddAssign for Vector2 {
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}

impl Index<usize> for Vector2 {
    type Output = f64;
    fn index(&self, i: usize) -> &f64 {
        match i {
            0 => &self.x,
            1 => &self.y,
            _ => panic!("Vector2 index out of range: {i}"),
        }
    }
}

impl IndexMut<usize> for Vector2 {
    fn index_mut(&mut self, i: usize) -> &mut f64 {
        match i {
            0 => &mut self.x,
            1 => &mut self.y,
            _ => panic!("Vector2 index out of range: {i}"),
        }
    }
}

impl Sum for Vector2 {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Vector2::ZERO, Add::add)
    }
}

/// So that `slice.iter().sum::<Vector2>()` works without `.copied()`.
impl<'a> Sum<&'a Vector2> for Vector2 {
    fn sum<I: Iterator<Item = &'a Vector2>>(iter: I) -> Self {
        iter.copied().sum()
    }
}

// Alternative approaches: a generic `impl<T: Into<f64>> Mul<T> for Vector2` looks tempting, but
// type inference on float literals gets awkward. Keep operator impls concrete unless you need the
// generality. For non-Copy types (e.g. a heap-backed BigVec) you'd also add `impl Add<&BigVec>
// for &BigVec` so users can write `&a + &b` without moving.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_sub_neg() {
        let a = Vector2::new(1.0, 2.0);
        let b = Vector2::new(3.0, -1.0);
        assert_eq!(a + b, Vector2::new(4.0, 1.0));
        assert_eq!(a - b, Vector2::new(-2.0, 3.0));
        assert_eq!(-a, Vector2::new(-1.0, -2.0));
        // Copy: `a` and `b` are still usable after being "moved" into operators.
        assert_eq!(a + b - b, a);
    }

    #[test]
    fn scalar_mul_both_sides() {
        let v = Vector2::new(1.5, -2.0);
        assert_eq!(v * 2.0, Vector2::new(3.0, -4.0));
        assert_eq!(2.0 * v, Vector2::new(3.0, -4.0));
        assert_eq!(0.0 * v, Vector2::ZERO);
    }

    #[test]
    fn add_assign_accumulates() {
        let mut p = Vector2::ZERO;
        for _ in 0..3 {
            p += Vector2::new(1.0, 0.5);
        }
        assert_eq!(p, Vector2::new(3.0, 1.5));
    }

    #[test]
    fn index_and_index_mut() {
        let mut v = Vector2::new(7.0, 8.0);
        assert_eq!(v[0], 7.0);
        assert_eq!(v[1], 8.0);
        v[1] = 5.0;
        v[0] += 1.0;
        assert_eq!(v, Vector2::new(8.0, 5.0));
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn index_out_of_range_panics() {
        let v = Vector2::ZERO;
        let _ = v[2];
    }

    #[test]
    fn sum_owned_and_borrowed() {
        let vs = vec![Vector2::new(1.0, 1.0), Vector2::new(2.0, 3.0), Vector2::new(-1.0, 0.0)];
        let by_ref: Vector2 = vs.iter().sum();
        let by_val: Vector2 = vs.into_iter().sum();
        assert_eq!(by_ref, Vector2::new(2.0, 4.0));
        assert_eq!(by_val, by_ref);
        let empty: Vec<Vector2> = vec![];
        assert_eq!(empty.iter().sum::<Vector2>(), Vector2::ZERO);
    }

    #[test]
    fn dot_and_length() {
        assert_eq!(Vector2::new(1.0, 2.0).dot(Vector2::new(3.0, 4.0)), 11.0);
        assert_eq!(Vector2::new(3.0, 4.0).length(), 5.0);
    }

    #[test]
    fn expression_composes() {
        let a = Vector2::new(1.0, 0.0);
        let b = Vector2::new(0.0, 1.0);
        assert_eq!(-(2.0 * a + b * 3.0) + a, Vector2::new(-1.0, -3.0));
    }
}
