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
    // ---- internal rules (all start with `@go`, so they must come before the entry arm) ----

    // Done: exactly one value left. Parenthesize so the result composes inside larger exprs.
    (@go [$r:expr]) => { ($r) };
    // Done, but the stack is empty or has several values: a user error.
    (@go [$($s:expr),*]) => {
        compile_error!("rpn!: expression must leave exactly one value on the stack")
    };

    // Binary operators: pop two (`b` on top, then `a`), push `(a op b)`.
    // One arm per operator: `macro_rules!` cannot capture "an operator" generically and then use it
    // in a matcher position, but each arm is tiny. (A `$op:tt` arm would also swallow literals.)
    (@go [$b:expr, $a:expr $(, $rest:expr)*] + $($tail:tt)*) => { rpn!(@go [($a + $b) $(, $rest)*] $($tail)*) };
    (@go [$b:expr, $a:expr $(, $rest:expr)*] - $($tail:tt)*) => { rpn!(@go [($a - $b) $(, $rest)*] $($tail)*) };
    (@go [$b:expr, $a:expr $(, $rest:expr)*] * $($tail:tt)*) => { rpn!(@go [($a * $b) $(, $rest)*] $($tail)*) };
    (@go [$b:expr, $a:expr $(, $rest:expr)*] / $($tail:tt)*) => { rpn!(@go [($a / $b) $(, $rest)*] $($tail)*) };
    (@go [$b:expr, $a:expr $(, $rest:expr)*] % $($tail:tt)*) => { rpn!(@go [($a % $b) $(, $rest)*] $($tail)*) };

    // Values: literals (including `-2`, which the `literal` fragment accepts as one unit) and
    // identifiers. These come AFTER the operators: precedence by arm order.
    (@go [$($s:expr),*] $n:literal $($tail:tt)*) => { rpn!(@go [$n $(, $s)*] $($tail)*) };
    (@go [$($s:expr),*] $v:ident $($tail:tt)*) => { rpn!(@go [$v $(, $s)*] $($tail)*) };

    // Anything else (unknown operator, or an operator with fewer than two values).
    (@go [$($s:expr),*] $other:tt $($tail:tt)*) => {
        compile_error!(concat!("rpn!: unexpected token `", stringify!($other), "` (unknown operator or stack underflow)"))
    };

    // ---- entry point ----
    ($($t:tt)*) => { rpn!(@go [] $($t)*) };
}

/// Proof that the expansion is a constant expression.
pub const TWENTY: i32 = rpn!(2 3 + 4 *);

/// Uses `rpn!` with runtime identifiers: `(a + b) * (a - b)`.
pub fn diff_of_squares(a: i64, b: i64) -> i64 {
    rpn!(a b + a b - *)
}

// Expansion trace for `rpn!(2 3 + 4 *)` (each line is one recursive step):
//
//   rpn!(@go [] 2 3 + 4 *)
//   rpn!(@go [2] 3 + 4 *)
//   rpn!(@go [3, 2] + 4 *)
//   rpn!(@go [(2 + 3)] 4 *)
//   rpn!(@go [4, (2 + 3)] *)
//   rpn!(@go [((2 + 3) * 4)])
//   (((2 + 3) * 4))
//
// Recursion depth = number of tokens. Fine for expressions, but a muncher fed thousands of
// tokens hits `#![recursion_limit]` (default 128) and makes compile times quadratic, because
// every step re-matches the whole remaining input against every arm.
//
// Alternative approaches: a `const fn` evaluating a `&str` would work for literals, but could not
// mention runtime variables and would report errors only at evaluation time. The macro gives
// errors at the call site and zero runtime parsing.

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
