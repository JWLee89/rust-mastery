//! # ex01 — `Box<T>` for recursive types: an expression tree
//!
//! **Difficulty:** ★
//!
//! **Goal:** model arithmetic expressions as a recursive enum. A recursive type needs
//! indirection, because otherwise its size would be infinite (`E0072`). `Box` gives it
//! that indirection: a `Box<Expr>` is one pointer (8 bytes), however deep the tree goes.
//!
//! **Concepts:** `Box::new`, recursive enums, matching through a box (`match &**b` or
//! auto-deref), moving out of a `Box` with `*b`, structural recursion, `Display`.
//!
//! **Hints:**
//! 1. `eval` is a `match self` with one arm per variant. Calling a method on a `Box<Expr>`
//!    auto-derefs, so `a.eval()` works when `a: &Box<Expr>`.
//! 2. `depth` of a leaf is 1. A node's depth is 1 + the max of its children's depths.
//! 3. `simplify` takes `self` by value. To get the `Expr` out of a `Box<Expr>`, write `*b`
//!    (moving out of a box is special: only `Box` allows it).
//! 4. For `Display`, put parentheses around every binary operation: `(1 + (2 * 3))`.
//!
//! **Run:** `cargo test -p m08-exercises ex01`

use std::fmt;

/// An arithmetic expression over `i64`.
///
/// Memory: each `Box<Expr>` is a thin pointer to a heap allocation holding exactly one `Expr`.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(i64),
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
}

// Small constructor helpers keep tests readable and hide the `Box::new` noise.
pub fn num(n: i64) -> Expr {
    Expr::Num(n)
}
pub fn neg(e: Expr) -> Expr {
    Expr::Neg(Box::new(e))
}
pub fn add(a: Expr, b: Expr) -> Expr {
    Expr::Add(Box::new(a), Box::new(b))
}
pub fn mul(a: Expr, b: Expr) -> Expr {
    Expr::Mul(Box::new(a), Box::new(b))
}

impl Expr {
    /// Evaluates the expression. Use wrapping arithmetic so overflow never panics.
    pub fn eval(&self) -> i64 {
        todo!()
    }

    /// Number of nodes on the longest root-to-leaf path. `Num` has depth 1.
    pub fn depth(&self) -> usize {
        todo!()
    }

    /// Total number of nodes in the tree.
    pub fn node_count(&self) -> usize {
        todo!()
    }

    /// Applies these rewrite rules bottom-up (simplify children first):
    /// - `x + 0` and `0 + x` become `x`
    /// - `x * 1` and `1 * x` become `x`
    /// - `x * 0` and `0 * x` become `0`
    /// - `-(-x)` becomes `x`
    /// - `-(Num(n))` becomes `Num(-n)` (wrapping)
    pub fn simplify(self) -> Expr {
        todo!()
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Predict the output: what is `size_of::<Expr>()` on a 64-bit target?
/// (Largest variant is two boxes = 16 bytes, plus a discriminant... or is it?
/// Think about which niche the compiler can use. Then check with a test.)
pub fn predicted_size_of_expr() -> usize {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Expr {
        // (1 + (2 * 3))
        add(num(1), mul(num(2), num(3)))
    }

    #[test]
    fn eval_simple() {
        assert_eq!(num(7).eval(), 7);
        assert_eq!(sample().eval(), 7);
        assert_eq!(neg(sample()).eval(), -7);
    }

    #[test]
    fn eval_wraps_instead_of_panicking() {
        assert_eq!(add(num(i64::MAX), num(1)).eval(), i64::MIN);
        assert_eq!(neg(num(i64::MIN)).eval(), i64::MIN);
    }

    #[test]
    fn depth_and_count() {
        assert_eq!(num(1).depth(), 1);
        assert_eq!(sample().depth(), 3);
        assert_eq!(sample().node_count(), 5);
        assert_eq!(neg(neg(num(1))).depth(), 3);
    }

    #[test]
    fn display_parenthesizes() {
        assert_eq!(sample().to_string(), "(1 + (2 * 3))");
        assert_eq!(neg(add(num(1), num(-2))).to_string(), "-(1 + -2)");
    }

    #[test]
    fn simplify_identities() {
        assert_eq!(add(num(0), num(5)).simplify(), num(5));
        assert_eq!(add(num(5), num(0)).simplify(), num(5));
        assert_eq!(mul(num(1), num(5)).simplify(), num(5));
        assert_eq!(mul(sample(), num(0)).simplify(), num(0));
        assert_eq!(neg(neg(sample())).simplify(), sample());
        assert_eq!(neg(num(4)).simplify(), num(-4));
    }

    #[test]
    fn simplify_is_bottom_up() {
        // ((0 + x) * (1 * 1)) -> x
        let x = add(num(2), num(3));
        let e = mul(add(num(0), x.clone()), mul(num(1), num(1)));
        assert_eq!(e.simplify(), x);
    }

    #[test]
    fn simplify_preserves_value() {
        let e = add(mul(num(3), add(num(0), num(4))), neg(neg(num(5))));
        let v = e.eval();
        assert_eq!(e.simplify().eval(), v);
    }

    #[test]
    fn size_prediction() {
        assert_eq!(predicted_size_of_expr(), std::mem::size_of::<Expr>());
        assert_eq!(std::mem::size_of::<Box<Expr>>(), std::mem::size_of::<usize>());
        assert_eq!(std::mem::size_of::<Option<Box<Expr>>>(), std::mem::size_of::<usize>());
    }
}
