//! # ex12 — Tree-walking interpreter (capstone 4, stage 3)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** evaluate the AST from ex11. Values are `Int(i64)` or `Bool(bool)`. Semantics:
//!
//! - Arithmetic is **checked**: overflow is an error, never a wrap or a panic.
//!   `/` and `%` truncate toward zero like Rust; dividing by zero is `DivisionByZero`.
//!   `a ^ b` needs `b >= 0` (`NegativeExponent`) and uses `checked_pow`; an exponent that
//!   does not fit in `u32` is reported as `Overflow`.
//! - `== !=` work on two values of the **same** type; `< <= > >=` only on ints.
//! - `&&` / `||` short-circuit: the right side is not evaluated if the left decides.
//!   Both sides must be bools.
//! - `if` needs a bool condition. Unary `-` needs an int, `!` a bool.
//! - `let` introduces a variable in the current block scope (shadowing allowed); it
//!   disappears at the end of the block. Assignment updates the **innermost** visible
//!   binding and fails with `UndefinedVariable` if there is none.
//! - Expression statements are evaluated for their errors/effects and discarded.
//!
//! ```text
//!   env (a Vec used as a stack of bindings):
//!   let x = 1; { let x = 2; let y = 3; x + y }  x
//!                  ^ block start: mark = env.len() = 1
//!   [("x",1)] → [("x",1),("x",2),("y",3)] → truncate(mark) → [("x",1)]
//!   lookup = search from the END, so the innermost binding wins
//! ```
//!
//! **Concepts:** recursive `match` over a `Box`ed AST, an environment as a flat
//! `Vec<(String, Value)>` with scope marks (cheap, cache-friendly; no `HashMap` per scope),
//! error enums, `checked_*` arithmetic, short-circuit evaluation.
//!
//! **Hints:**
//! 1. `fn eval(&mut self, e: &Expr) -> Result<Value, EvalError>` and
//!    `fn exec_body(&mut self, b: &Body) -> Result<Value, EvalError>`.
//! 2. Restore the scope mark even on error? Not needed here: an error aborts the whole run.
//! 3. Write `fn int(v: Value) -> Result<i64, EvalError>` and `fn boolean(..)` helpers.
//!
//! **Run:** `cargo test -p m15-exercises ex12`

use crate::ex11_pratt_parser::{BinOp, Body, Expr, ParseError, Stmt, UnOp, parse_program};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    Int(i64),
    Bool(bool),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{n}"),
            Value::Bool(b) => write!(f, "{b}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvalError {
    Parse(ParseError),
    UndefinedVariable(String),
    /// A human-readable description, e.g. `"expected int, found bool"`.
    TypeError(String),
    DivisionByZero,
    Overflow,
    NegativeExponent,
}

impl From<ParseError> for EvalError {
    fn from(e: ParseError) -> Self {
        EvalError::Parse(e)
    }
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalError::Parse(e) => write!(f, "parse error: {e}"),
            EvalError::UndefinedVariable(v) => write!(f, "undefined variable `{v}`"),
            EvalError::TypeError(m) => write!(f, "type error: {m}"),
            EvalError::DivisionByZero => f.write_str("division by zero"),
            EvalError::Overflow => f.write_str("integer overflow"),
            EvalError::NegativeExponent => f.write_str("negative exponent"),
        }
    }
}

impl std::error::Error for EvalError {}

pub(crate) fn type_name(v: Value) -> &'static str {
    todo!()
}

pub(crate) fn int(v: Value) -> Result<i64, EvalError> {
    todo!()
}

pub(crate) fn boolean(v: Value) -> Result<bool, EvalError> {
    todo!()
}

/// Applies a **strict** (non-short-circuit) binary operator. Shared with the VM (ex13) so both
/// back ends agree by construction on every arithmetic and comparison rule.
pub(crate) fn apply_binary(op: BinOp, l: Value, r: Value) -> Result<Value, EvalError> {
    todo!()
}

pub(crate) fn apply_unary(op: UnOp, v: Value) -> Result<Value, EvalError> {
    todo!()
}

#[derive(Debug, Default)]
pub struct Interpreter {
    env: Vec<(String, Value)>,
}

impl Interpreter {
    pub fn new() -> Self {
        todo!()
    }

    fn lookup(&self, name: &str) -> Result<Value, EvalError> {
        todo!()
    }

    pub fn eval(&mut self, e: &Expr) -> Result<Value, EvalError> {
        todo!()
    }

    pub fn exec_body(&mut self, body: &Body) -> Result<Value, EvalError> {
        todo!()
    }
}

/// Parses and runs a whole program.
pub fn run(src: &str) -> Result<Value, EvalError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(src: &str) -> Value {
        run(src).unwrap_or_else(|e| panic!("{src:?} failed: {e}"))
    }

    fn i(n: i64) -> Value {
        Value::Int(n)
    }

    fn b(x: bool) -> Value {
        Value::Bool(x)
    }

    #[test]
    fn arithmetic() {
        assert_eq!(ok("1 + 2 * 3"), i(7));
        assert_eq!(ok("(1 + 2) * 3"), i(9));
        assert_eq!(ok("10 - 3 - 2"), i(5));
        assert_eq!(ok("2 ^ 3 ^ 2"), i(512));
        assert_eq!(ok("-2 ^ 2"), i(-4));
        assert_eq!(ok("7 / 2"), i(3));
        assert_eq!(ok("-7 / 2"), i(-3), "truncates toward zero");
        assert_eq!(ok("-7 % 3"), i(-1));
        assert_eq!(ok("2 ^ 0"), i(1));
    }

    #[test]
    fn comparisons_and_logic() {
        assert_eq!(ok("1 < 2"), b(true));
        assert_eq!(ok("2 <= 2 && 3 > 4"), b(false));
        assert_eq!(ok("1 + 1 == 2"), b(true));
        assert_eq!(ok("true != false"), b(true));
        assert_eq!(ok("!(1 >= 2) || false"), b(true));
    }

    #[test]
    fn short_circuit_skips_errors() {
        assert_eq!(ok("false && 1 / 0 == 0"), b(false));
        assert_eq!(ok("true || undefined_var"), b(true));
        assert_eq!(run("true && 1 / 0 == 0"), Err(EvalError::DivisionByZero));
    }

    #[test]
    fn let_shadowing_and_scopes() {
        assert_eq!(ok("let x = 1; let x = x + 10; x"), i(11));
        assert_eq!(ok("let x = 1; let y = { let x = 2; x * 10 }; x + y"), i(21));
        assert_eq!(
            run("{ let inner = 1; inner }; inner"),
            Err(EvalError::UndefinedVariable("inner".into()))
        );
    }

    #[test]
    fn assignment_updates_innermost_visible_binding() {
        assert_eq!(ok("let x = 1; x = x + 1; x = x * 10; x"), i(20));
        assert_eq!(
            ok("let x = 1; { x = 5; 0 }; x"),
            i(5),
            "outer binding updated"
        );
        assert_eq!(
            ok("let x = 1; { let x = 2; x = 3; 0 }; x"),
            i(1),
            "shadow updated"
        );
        assert_eq!(
            run("y = 1; 0"),
            Err(EvalError::UndefinedVariable("y".into()))
        );
    }

    #[test]
    fn if_expressions() {
        assert_eq!(ok("if 1 < 2 { 10 } else { 20 }"), i(10));
        assert_eq!(
            ok("let n = 15; if n % 15 == 0 { 3 } else if n % 5 == 0 { 2 } else { 1 }"),
            i(3)
        );
        assert_eq!(
            ok("if false { 1 / 0 } else { 2 }"),
            i(2),
            "untaken branch not evaluated"
        );
    }

    #[test]
    fn type_errors() {
        assert_eq!(
            run("1 + true"),
            Err(EvalError::TypeError("expected int, found bool".into()))
        );
        assert_eq!(
            run("!5"),
            Err(EvalError::TypeError("expected bool, found int".into()))
        );
        assert_eq!(
            run("if 1 { 2 } else { 3 }"),
            Err(EvalError::TypeError("expected bool, found int".into()))
        );
        assert_eq!(
            run("1 == true"),
            Err(EvalError::TypeError("cannot compare int with bool".into()))
        );
        assert_eq!(
            run("true < false"),
            Err(EvalError::TypeError("expected int, found bool".into()))
        );
        assert_eq!(
            run("true && 1"),
            Err(EvalError::TypeError("expected bool, found int".into()))
        );
        assert_eq!(
            run("1 < 2 < 3"),
            Err(EvalError::TypeError("expected int, found bool".into()))
        );
    }

    #[test]
    fn arithmetic_errors() {
        assert_eq!(run("1 / 0"), Err(EvalError::DivisionByZero));
        assert_eq!(run("1 % 0"), Err(EvalError::DivisionByZero));
        assert_eq!(run("9223372036854775807 + 1"), Err(EvalError::Overflow));
        assert_eq!(run("-9223372036854775807 - 1"), Ok(i(i64::MIN)));
        assert_eq!(
            run("(-9223372036854775807 - 1) / -1"),
            Err(EvalError::Overflow)
        );
        assert_eq!(run("-(-9223372036854775807 - 1)"), Err(EvalError::Overflow));
        assert_eq!(run("2 ^ 63"), Err(EvalError::Overflow));
        assert_eq!(run("2 ^ -1"), Err(EvalError::NegativeExponent));
        assert_eq!(run("1 ^ 99999999999"), Err(EvalError::Overflow));
    }

    #[test]
    fn expression_statement_errors_still_surface() {
        assert_eq!(run("1 / 0; 5"), Err(EvalError::DivisionByZero));
    }

    #[test]
    fn parse_errors_are_wrapped() {
        assert!(matches!(run("let x = ;"), Err(EvalError::Parse(_))));
    }

    #[test]
    fn display() {
        assert_eq!(ok("3").to_string(), "3");
        assert_eq!(ok("1 > 2").to_string(), "false");
        assert_eq!(
            EvalError::UndefinedVariable("q".into()).to_string(),
            "undefined variable `q`"
        );
    }
}
