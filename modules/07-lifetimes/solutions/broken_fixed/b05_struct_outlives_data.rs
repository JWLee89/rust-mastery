//! b05 fixed. A `Parser<'a>` is a *view*; it cannot outlive the text it views. `build` created
//! the text locally and tried to return a view of it. Fix: the caller owns the input and lends
//! it in; the returned parser borrows from the caller's data.
//!
//! (If you truly need a self-contained value, make an owning type that stores the `String` and
//! creates a `Parser<'_>` on demand from `&self` — see b13.)

pub struct Parser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a str) -> Self {
        Parser { input, pos: 0 }
    }
    pub fn rest(&self) -> &'a str {
        &self.input[self.pos..]
    }
}

pub fn build(input: &str) -> Parser<'_> {
    Parser::new(input)
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let owned = String::from("let x = 1;");
        let p = super::build(&owned);
        assert_eq!(p.rest(), "let x = 1;");
    }
}
