//! b03 — E0072: recursive type has infinite size
//! Make the expression tree compile. Keep it an enum.
//! Run: rustc --edition 2024 --crate-type lib broken/b03_recursive_enum.rs
//! Hint: what is `size_of::<Expr>()` if an `Expr` contains an `Expr` inline?
//! Put an indirection (a pointer of known size) in between.

pub enum Expr {
    Num(i64),
    Neg(Expr),
    Add(Expr, Expr),
}

pub fn eval(e: &Expr) -> i64 {
    match e {
        Expr::Num(n) => *n,
        Expr::Neg(inner) => -eval(inner),
        Expr::Add(a, b) => eval(a) + eval(b),
    }
}
