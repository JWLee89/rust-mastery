//! b01 — a recursive AST enum (E0072)
//!
//! Task: make this compile without changing what the enum can represent.
//! Run:  rustc --edition 2024 --crate-type lib broken/b01_recursive_ast.rs
//!
//! Hint 1: What is `size_of::<Expr>()` if an `Expr` contains an `Expr` by value?
//! Hint 2: Put the recursive fields behind a pointer with a known size.

pub enum Expr {
    Int(i64),
    Neg(Expr),
    Add(Expr, Expr),
}

pub fn eval(e: &Expr) -> i64 {
    match e {
        Expr::Int(n) => *n,
        Expr::Neg(inner) => -eval(inner),
        Expr::Add(a, b) => eval(a) + eval(b),
    }
}
