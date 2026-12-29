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
    match v {
        Value::Int(_) => "int",
        Value::Bool(_) => "bool",
    }
}

pub(crate) fn int(v: Value) -> Result<i64, EvalError> {
    match v {
        Value::Int(n) => Ok(n),
        other => Err(EvalError::TypeError(format!(
            "expected int, found {}",
            type_name(other)
        ))),
    }
}

pub(crate) fn boolean(v: Value) -> Result<bool, EvalError> {
    match v {
        Value::Bool(b) => Ok(b),
        other => Err(EvalError::TypeError(format!(
            "expected bool, found {}",
            type_name(other)
        ))),
    }
}

/// Applies a **strict** (non-short-circuit) binary operator. Shared with the VM (ex13) so both
/// back ends agree by construction on every arithmetic and comparison rule.
pub(crate) fn apply_binary(op: BinOp, l: Value, r: Value) -> Result<Value, EvalError> {
    use BinOp::*;
    Ok(match op {
        Add => Value::Int(int(l)?.checked_add(int(r)?).ok_or(EvalError::Overflow)?),
        Sub => Value::Int(int(l)?.checked_sub(int(r)?).ok_or(EvalError::Overflow)?),
        Mul => Value::Int(int(l)?.checked_mul(int(r)?).ok_or(EvalError::Overflow)?),
        Div | Rem => {
            let (a, b) = (int(l)?, int(r)?);
            if b == 0 {
                return Err(EvalError::DivisionByZero);
            }
            // i64::MIN / -1 overflows: checked_div catches it.
            let v = if op == Div {
                a.checked_div(b)
            } else {
                a.checked_rem(b)
            };
            Value::Int(v.ok_or(EvalError::Overflow)?)
        }
        Pow => {
            let (a, b) = (int(l)?, int(r)?);
            if b < 0 {
                return Err(EvalError::NegativeExponent);
            }
            let exp = u32::try_from(b).map_err(|_| EvalError::Overflow)?;
            Value::Int(a.checked_pow(exp).ok_or(EvalError::Overflow)?)
        }
        Eq | Ne => {
            if type_name(l) != type_name(r) {
                return Err(EvalError::TypeError(format!(
                    "cannot compare {} with {}",
                    type_name(l),
                    type_name(r)
                )));
            }
            Value::Bool((l == r) == (op == Eq))
        }
        Lt => Value::Bool(int(l)? < int(r)?),
        Le => Value::Bool(int(l)? <= int(r)?),
        Gt => Value::Bool(int(l)? > int(r)?),
        Ge => Value::Bool(int(l)? >= int(r)?),
        And | Or => unreachable!("short-circuit operators are handled by the caller"),
    })
}

pub(crate) fn apply_unary(op: UnOp, v: Value) -> Result<Value, EvalError> {
    match op {
        UnOp::Neg => Ok(Value::Int(
            int(v)?.checked_neg().ok_or(EvalError::Overflow)?,
        )),
        UnOp::Not => Ok(Value::Bool(!boolean(v)?)),
    }
}

#[derive(Debug, Default)]
pub struct Interpreter {
    env: Vec<(String, Value)>,
}

impl Interpreter {
    pub fn new() -> Self {
        Self::default()
    }

    fn lookup(&self, name: &str) -> Result<Value, EvalError> {
        self.env
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|&(_, v)| v)
            .ok_or_else(|| EvalError::UndefinedVariable(name.to_owned()))
    }

    pub fn eval(&mut self, e: &Expr) -> Result<Value, EvalError> {
        match e {
            Expr::Int(n) => Ok(Value::Int(*n)),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Var(name) => self.lookup(name),
            Expr::Unary { op, rhs } => {
                let v = self.eval(rhs)?;
                apply_unary(*op, v)
            }
            Expr::Binary {
                op: BinOp::And,
                lhs,
                rhs,
            } => {
                if !boolean(self.eval(lhs)?)? {
                    return Ok(Value::Bool(false)); // rhs never evaluated
                }
                Ok(Value::Bool(boolean(self.eval(rhs)?)?))
            }
            Expr::Binary {
                op: BinOp::Or,
                lhs,
                rhs,
            } => {
                if boolean(self.eval(lhs)?)? {
                    return Ok(Value::Bool(true));
                }
                Ok(Value::Bool(boolean(self.eval(rhs)?)?))
            }
            Expr::Binary { op, lhs, rhs } => {
                // Evaluate left then right: order is observable through errors.
                let l = self.eval(lhs)?;
                let r = self.eval(rhs)?;
                apply_binary(*op, l, r)
            }
            Expr::If { cond, then, else_ } => {
                if boolean(self.eval(cond)?)? {
                    self.eval(then)
                } else {
                    self.eval(else_)
                }
            }
            Expr::Block(body) => self.exec_body(body),
        }
    }

    pub fn exec_body(&mut self, body: &Body) -> Result<Value, EvalError> {
        let mark = self.env.len();
        for stmt in &body.stmts {
            match stmt {
                Stmt::Let { name, value } => {
                    let v = self.eval(value)?;
                    self.env.push((name.clone(), v));
                }
                Stmt::Assign { name, value } => {
                    let v = self.eval(value)?;
                    let slot = self
                        .env
                        .iter_mut()
                        .rev()
                        .find(|(n, _)| n == name)
                        .ok_or_else(|| EvalError::UndefinedVariable(name.clone()))?;
                    slot.1 = v;
                }
                Stmt::Expr(e) => {
                    self.eval(e)?;
                }
            }
        }
        let result = self.eval(&body.result)?;
        self.env.truncate(mark); // end of scope: drop this block's bindings
        Ok(result)
    }
}

/// Parses and runs a whole program.
pub fn run(src: &str) -> Result<Value, EvalError> {
    let program = parse_program(src)?;
    Interpreter::new().exec_body(&program)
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
