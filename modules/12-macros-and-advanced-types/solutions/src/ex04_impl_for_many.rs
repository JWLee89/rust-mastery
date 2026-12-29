//! # ex04 — Macros that stamp out impls (and generics that consume them)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** the most common *real-world* use of `macro_rules!` is not fancy DSLs; it is
//! generating near-identical `impl` blocks that generics cannot express. std does this for every
//! integer type (`library/core/src/num/mod.rs` is full of `int_impl!` / `uint_impl!`).
//!
//! Part A: complete `impl_zero!` so that it implements `Zero` for every listed integer and float
//! type. `zero()` returns `0` / `0.0`, `is_zero` compares with it, and `type_name()` returns the
//! type as written in the invocation (`"u8"`, `"f64"`), via `stringify!`.
//!
//! Part B: complete `impl_op!` so that `impl_op!(Add, add, +)` implements `std::ops::Add for V2`
//! component-wise (and the same for `Sub`, `Mul`). The operator is captured as a `tt`.
//!
//! Part C: implement the *generic* functions `sum` and `count_zeros`, which work for every type
//! the macro covered. Macro = producer of impls, generics = consumer. That's the division of labor.
//!
//! **Concepts:** `ty` and `tt` fragments, multiple repetition groups in one matcher, `stringify!`,
//! "why can't this be a blanket impl?" (no std trait gives you the literal `0` for all numbers).
//!
//! **Hints (progressive):**
//! 1. The skeleton is already written: replace the `todo!()`s *inside the macros*.
//! 2. The literal `0` adopts whatever integer type is expected; floats need `0.0`. That difference is exactly why
//!    there are two repetition groups.
//! 3. `stringify!($i)` turns the captured type back into a `&'static str` at compile time.
//! 4. Part B body: `V2 { x: self.x $op rhs.x, y: self.y $op rhs.y }`.
//!
//! **Run:** `cargo test -p m12-exercises ex04`

use std::ops::Add;

/// Types with an additive identity.
pub trait Zero: Sized {
    fn zero() -> Self;
    fn is_zero(&self) -> bool;
    /// The type's name as written in the `impl_zero!` invocation.
    fn type_name() -> &'static str;
}

macro_rules! impl_zero {
    (int: $($i:ty),* ; float: $($f:ty),* $(;)?) => {
        // Two independent repetition groups; each `$( ... )*` iterates over its own variable.
        $(
            impl Zero for $i {
                #[inline]
                fn zero() -> Self {
                    0
                }
                #[inline]
                fn is_zero(&self) -> bool {
                    *self == 0
                }
                fn type_name() -> &'static str {
                    // `stringify!` runs at expansion time: zero runtime cost, and the name is
                    // exactly what the invocation wrote (unlike `std::any::type_name`, whose
                    // output format is explicitly unspecified).
                    stringify!($i)
                }
            }
        )*
        $(
            impl Zero for $f {
                #[inline]
                fn zero() -> Self {
                    0.0
                }
                #[inline]
                fn is_zero(&self) -> bool {
                    // `-0.0 == 0.0` is true under IEEE 754, which is what we want here.
                    *self == 0.0
                }
                fn type_name() -> &'static str {
                    stringify!($f)
                }
            }
        )*
    };
}

impl_zero!(int: u8, u16, u32, u64, usize, i8, i16, i32, i64, isize; float: f32, f64);

/// Sum of a slice, starting from `T::zero()`. Empty slice -> zero.
pub fn sum<T: Zero + Copy + Add<Output = T>>(xs: &[T]) -> T {
    // `fold` with an explicit identity. (`Iterator::sum` would need `T: Sum`, a different trait.)
    xs.iter().fold(T::zero(), |acc, &x| acc + x)
}

/// How many elements are zero.
pub fn count_zeros<T: Zero>(xs: &[T]) -> usize {
    xs.iter().filter(|x| x.is_zero()).count()
}

/// A tiny 2D vector for Part B.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct V2 {
    pub x: i32,
    pub y: i32,
}

macro_rules! impl_op {
    ($tr:ident, $method:ident, $op:tt) => {
        impl ::std::ops::$tr for V2 {
            type Output = V2;
            #[inline]
            fn $method(self, rhs: V2) -> V2 {
                // `$op` is a single token tree (`+`, `-`, `*`), pasted back verbatim.
                V2 {
                    x: self.x $op rhs.x,
                    y: self.y $op rhs.y,
                }
            }
        }
    };
}

impl_op!(Add, add, +);
impl_op!(Sub, sub, -);
impl_op!(Mul, mul, *);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_for_ints_and_floats() {
        assert_eq!(u8::zero(), 0);
        assert_eq!(i64::zero(), 0);
        assert_eq!(f64::zero(), 0.0);
        assert_eq!(f32::zero(), 0.0);
        assert!(0usize.is_zero());
        assert!(!3i16.is_zero());
        assert!((-0.0f64).is_zero());
        assert!(!f32::NAN.is_zero());
    }

    #[test]
    fn type_names_come_from_stringify() {
        assert_eq!(<u8 as Zero>::type_name(), "u8");
        assert_eq!(<isize as Zero>::type_name(), "isize");
        assert_eq!(<f32 as Zero>::type_name(), "f32");
    }

    #[test]
    fn generic_sum() {
        assert_eq!(sum(&[1u32, 2, 3]), 6);
        assert_eq!(sum::<i8>(&[]), 0);
        assert_eq!(sum(&[0.5f64, 0.25]), 0.75);
    }

    #[test]
    fn generic_count_zeros() {
        assert_eq!(count_zeros(&[0, 1, 0, 2]), 2);
        assert_eq!(count_zeros(&[0.0, -0.0, 1.0]), 2);
        assert_eq!(count_zeros::<u64>(&[]), 0);
    }

    #[test]
    fn operators_from_macro() {
        let a = V2 { x: 3, y: 4 };
        let b = V2 { x: 1, y: 2 };
        assert_eq!(a + b, V2 { x: 4, y: 6 });
        assert_eq!(a - b, V2 { x: 2, y: 2 });
        assert_eq!(a * b, V2 { x: 3, y: 8 });
    }
}
