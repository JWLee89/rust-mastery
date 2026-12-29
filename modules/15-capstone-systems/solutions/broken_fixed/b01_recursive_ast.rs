//! b01 fixed. An enum's size is the size of its largest variant (plus tag). If `Expr`
//! contained `Expr` by value, `size_of::<Expr>()` would be infinite, so rustc rejects it
//! (E0072). `Box<Expr>` is one pointer (8 bytes on 64-bit), so the size becomes finite:
//! `Add(Box, Box)` = 16 bytes of payload + tag = 24 bytes total.
//!
//! Alternative: an arena (`Vec<Expr>` + `ExprId(u32)` indices) avoids one heap allocation per
//! node and halves the size of each child reference.

pub enum Expr {
    Int(i64),
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
}

pub fn eval(e: &Expr) -> i64 {
    match e {
        Expr::Int(n) => *n,
        // `inner: &Box<Expr>` auto-derefs to `&Expr` at the call.
        Expr::Neg(inner) => -eval(inner),
        Expr::Add(a, b) => eval(a) + eval(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_and_has_finite_size() {
        let e = Expr::Add(Box::new(Expr::Int(2)), Box::new(Expr::Neg(Box::new(Expr::Int(5)))));
        assert_eq!(eval(&e), -3);
        assert_eq!(std::mem::size_of::<Expr>(), 24);
    }
}
