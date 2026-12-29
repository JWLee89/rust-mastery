//! # ex08 — `rpn!`: a tt muncher with an accumulator
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** write `rpn!`, which turns a Reverse Polish Notation expression into an ordinary Rust
//! expression **at compile time**:
//!
//! ```text
//! rpn!(2 3 +)          // (2 + 3)
//! rpn!(2 3 + 4 *)      // ((2 + 3) * 4)
//! rpn!(10 x -)         // (10 - x)        identifiers are values too
//! rpn!(-2 3 *)         // (-2 * 3)        a negative literal is ONE `literal` fragment
//! rpn!(1 2)            // compile_error!: must leave exactly one value
//! rpn!(1 2 ^)          // compile_error!: unexpected token `^`
//! ```
//!
//! Supported operators: `+ - * / %`. Because the expansion is plain arithmetic on literals, it is
//! a constant expression: `const X: i32 = rpn!(2 3 + 4 *);` must work.
//!
//! **Concepts:** the *tt muncher* pattern (consume a few tokens from the front, recurse on the
//! rest), an *accumulator* (the value stack, carried in `[...]` through the recursion), internal
//! rules (`@go`), arm order as precedence, `compile_error!` for good diagnostics, `literal` vs
//! `ident` vs `tt` fragments.
//!
//! **Hints (progressive):**
//! 1. State = `(@go [stack] remaining tokens...)`. Keep the stack *top first*:
//!    `[b, a, rest...]` means `b` is on top. Entry arm: `($($t:tt)*) => { rpn!(@go [] $($t)*) }`.
//! 2. Pushing: `(@go [$($s:expr),*] $n:literal $($tail:tt)*) => { rpn!(@go [$n $(, $s)*] $($tail)*) }`.
//!    Do the same for `$v:ident`.
//! 3. Operator: `(@go [$b:expr, $a:expr $(, $rest:expr)*] + $($tail:tt)*) => { rpn!(@go [($a + $b) $(, $rest)*] $($tail)*) }`.
//!    Note the order `a + b`: `a` was pushed first.
//! 4. Put the operator arms **before** the literal arm: with two values on the stack, `- 2`
//!    must mean "subtract", not "push the literal -2". Arms are tried top to bottom.
//! 5. Finish with `(@go [$r:expr])`, then an arm that matches any other final stack and an arm
//!    `(@go [$($s:expr),*] $other:tt $($tail:tt)*)` that reports the unexpected token with
//!    `compile_error!(concat!("rpn!: unexpected token `", stringify!($other), "`"))`.
//!
//! **Run:** `cargo test -p m12-exercises ex08`

macro_rules! rpn {
    // TODO: replace these placeholder arms with the tt muncher described above.
    // The placeholder expands to the FIRST value only, so that every call site type-checks
    // (and the constants below stay constant expressions) while the tests fail.
    ($v:literal $($rest:tt)*) => {
        $v
    };
    ($v:ident $($rest:tt)*) => {
        $v
    };
}

/// Proof that the expansion is a constant expression.
pub const TWENTY: i32 = rpn!(2 3 + 4 *);

/// Uses `rpn!` with runtime identifiers: `(a + b) * (a - b)`.
pub fn diff_of_squares(a: i64, b: i64) -> i64 {
    rpn!(a b + a b - *)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_value() {
        let v: i32 = rpn!(42);
        assert_eq!(v, 42);
    }

    #[test]
    fn simple_binary_ops() {
        let add: i32 = rpn!(2 3 +);
        let sub: i32 = rpn!(10 4 -);
        let mul: i32 = rpn!(6 7 *);
        let div: i32 = rpn!(20 3 /);
        let rem: i32 = rpn!(20 3 %);
        assert_eq!((add, sub, mul, div, rem), (5, 6, 42, 6, 2));
    }

    #[test]
    fn operand_order_matters() {
        // a b - means a - b, not b - a.
        let v: i32 = rpn!(1 10 -);
        assert_eq!(v, -9);
        let w: i32 = rpn!(100 10 /);
        assert_eq!(w, 10);
    }

    #[test]
    fn nested_expressions() {
        let v: i32 = rpn!(2 3 + 4 *);
        assert_eq!(v, 20);
        // 5 1 2 + 4 * + 3 -  ==  5 + ((1 + 2) * 4) - 3  ==  14
        let w: i32 = rpn!(5 1 2 + 4 * + 3 -);
        assert_eq!(w, 14);
    }

    #[test]
    fn negative_literals() {
        let v: i32 = rpn!(-2 3 *);
        assert_eq!(v, -6);
        // With two values on the stack, `-` is the operator: 5 3 - 2 +  ==  (5 - 3) + 2
        let w: i32 = rpn!(5 3 - 2 +);
        assert_eq!(w, 4);
    }

    #[test]
    fn identifiers_and_floats() {
        let x = 1.5_f64;
        let y = 4.0_f64;
        let v: f64 = rpn!(x y * 2.0 +);
        assert_eq!(v, 8.0);
        assert_eq!(diff_of_squares(7, 3), 40);
    }

    #[test]
    fn composes_inside_larger_expressions() {
        // The result must be parenthesized: 2 * (1 + 2), not 2 * 1 + 2.
        let v: i32 = 2 * rpn!(1 2 +);
        assert_eq!(v, 6);
    }

    #[test]
    fn is_a_constant_expression() {
        const LOCAL: usize = rpn!(3 4 * 1 -);
        let arr = [0u8; LOCAL];
        assert_eq!(arr.len(), 11);
        assert_eq!(TWENTY, 20);
    }
}
