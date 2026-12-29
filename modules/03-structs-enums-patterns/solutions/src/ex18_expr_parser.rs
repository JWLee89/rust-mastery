//! # Exercise 18 — Tokenizer + recursive-descent parser with slice patterns (★★★★)
//!
//! **Goal:** the capstone of this module. Turn text like `"2 * (x + -3)"` into
//! tokens (an enum), parse the tokens into a tree (an enum), and evaluate it.
//! The parser consumes a `&[Token]` and uses **slice patterns** to look at the
//! next token(s): `[Token::Plus, rest @ ..]`.
//!
//! **Grammar** (lowest to highest precedence, binary ops left-associative):
//!
//! ```text
//! expr   := term   (('+' | '-') term)*
//! term   := unary  (('*' | '/') unary)*
//! unary  := '-' unary | atom
//! atom   := NUMBER | IDENT | '(' expr ')'
//! ```
//!
//! * NUMBER: one or more ASCII digits, fits in `i64` (else `ParseError::NumberTooBig`).
//! * IDENT: ASCII letter or `_`, then letters, digits, `_`.
//! * Whitespace is skipped. Any other char -> `ParseError::BadChar(c, byte_offset)`.
//! * `parse` requires *all* tokens to be consumed: leftovers ->
//!   `ParseError::Trailing(token)`. Running out mid-expression ->
//!   `ParseError::UnexpectedEnd`. A wrong token -> `ParseError::Unexpected(token)`.
//! * `eval` uses checked arithmetic: overflow or division by zero
//!   -> `None`; unknown variables -> `None`.
//!
//! **Signatures:** each parse function takes the remaining tokens and returns
//! the parsed node *plus the tokens it didn't consume*:
//! `fn parse_expr(tokens: &[Token]) -> Result<(Expr, &[Token]), ParseError>`.
//! (Lifetime elision ties the output slice to the input slice; Module 07.)
//!
//! **Hints (progressive):**
//! 1. Tokenizer: `let bytes = src.as_bytes(); let mut i = 0; while i < bytes.len() { match bytes[i] { b' ' | b'\t' | b'\n' => .., b'0'..=b'9' => .., .. } }`.
//!    Work on bytes; for `BadChar` recover the real `char` with
//!    `src[i..].chars().next()`.
//! 2. `parse_expr`: parse a term, then loop:
//!    `while let [op @ (Token::Plus | Token::Minus), tail @ ..] = rest { .. }`.
//! 3. `parse_atom`: `match tokens { [Token::Num(n), rest @ ..] => .., [Token::LParen, rest @ ..] => .., [t, ..] => Err(Unexpected(t.clone())), [] => Err(UnexpectedEnd) }`.
//! 4. After `( expr`, require `[Token::RParen, rest @ ..]`.
//!
//! **Run:** `cargo test -p m03-exercises ex18`

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Num(i64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    BadChar(char, usize),
    NumberTooBig,
    UnexpectedEnd,
    Unexpected(Token),
    Trailing(Token),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Num(i64),
    Var(String),
    Neg(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
}

pub fn tokenize(src: &str) -> Result<Vec<Token>, ParseError> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        // Single-byte tokens via a match that *returns an Option*: keeps the
        // multi-byte cases (numbers, identifiers) out of the table.
        let simple = match b {
            b'+' => Some(Token::Plus),
            b'-' => Some(Token::Minus),
            b'*' => Some(Token::Star),
            b'/' => Some(Token::Slash),
            b'(' => Some(Token::LParen),
            b')' => Some(Token::RParen),
            _ => None,
        };
        if let Some(t) = simple {
            tokens.push(t);
            i += 1;
            continue;
        }
        match b {
            b' ' | b'\t' | b'\n' | b'\r' => i += 1,
            b'0'..=b'9' => {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                // Slicing at `start..i` is safe: both are ASCII boundaries.
                let n = src[start..i]
                    .parse::<i64>()
                    .map_err(|_| ParseError::NumberTooBig)?;
                tokens.push(Token::Num(n));
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                tokens.push(Token::Ident(src[start..i].to_string()));
            }
            _ => {
                // `i` is always a char boundary here: we only ever advance past
                // ASCII bytes, so a non-ASCII lead byte starts a full char.
                let c = src[i..].chars().next().expect("i < len");
                return Err(ParseError::BadChar(c, i));
            }
        }
    }
    Ok(tokens)
}

/// Parse a complete expression; every token must be consumed.
pub fn parse(src: &str) -> Result<Expr, ParseError> {
    let tokens = tokenize(src)?;
    let (expr, rest) = parse_expr(&tokens)?;
    match rest {
        [] => Ok(expr),
        [t, ..] => Err(ParseError::Trailing(t.clone())),
    }
}

pub fn parse_expr(tokens: &[Token]) -> Result<(Expr, &[Token]), ParseError> {
    let (mut lhs, mut rest) = parse_term(tokens)?;
    // `while let` + slice pattern + `@` on an or-pattern: "while the next
    // token is + or -, bind it as `op` and the remainder as `tail`".
    while let [op @ (Token::Plus | Token::Minus), tail @ ..] = rest {
        let (rhs, after) = parse_term(tail)?;
        let op = if *op == Token::Plus { BinOp::Add } else { BinOp::Sub };
        // Building the node *in the loop* makes the operator left-associative:
        // 1 - 2 - 3 becomes (1 - 2) - 3.
        lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        rest = after;
    }
    Ok((lhs, rest))
}

pub fn parse_term(tokens: &[Token]) -> Result<(Expr, &[Token]), ParseError> {
    let (mut lhs, mut rest) = parse_unary(tokens)?;
    while let [op @ (Token::Star | Token::Slash), tail @ ..] = rest {
        let (rhs, after) = parse_unary(tail)?;
        let op = if *op == Token::Star { BinOp::Mul } else { BinOp::Div };
        lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        rest = after;
    }
    Ok((lhs, rest))
}

pub fn parse_unary(tokens: &[Token]) -> Result<(Expr, &[Token]), ParseError> {
    match tokens {
        [Token::Minus, rest @ ..] => {
            let (inner, rest) = parse_unary(rest)?;
            Ok((Expr::Neg(Box::new(inner)), rest))
        }
        _ => parse_atom(tokens),
    }
}

pub fn parse_atom(tokens: &[Token]) -> Result<(Expr, &[Token]), ParseError> {
    match tokens {
        [Token::Num(n), rest @ ..] => Ok((Expr::Num(*n), rest)),
        [Token::Ident(name), rest @ ..] => Ok((Expr::Var(name.clone()), rest)),
        [Token::LParen, rest @ ..] => {
            let (inner, rest) = parse_expr(rest)?;
            match rest {
                [Token::RParen, rest @ ..] => Ok((inner, rest)),
                [t, ..] => Err(ParseError::Unexpected(t.clone())),
                [] => Err(ParseError::UnexpectedEnd),
            }
        }
        [t, ..] => Err(ParseError::Unexpected(t.clone())),
        [] => Err(ParseError::UnexpectedEnd),
    }
}

/// Evaluate; `None` on overflow, division by zero or unknown variable.
pub fn eval(e: &Expr, env: &[(&str, i64)]) -> Option<i64> {
    match e {
        Expr::Num(n) => Some(*n),
        Expr::Var(v) => env.iter().find(|(k, _)| k == v).map(|&(_, x)| x),
        Expr::Neg(inner) => eval(inner, env)?.checked_neg(),
        Expr::Bin(op, a, b) => {
            let (x, y) = (eval(a, env)?, eval(b, env)?);
            match op {
                BinOp::Add => x.checked_add(y),
                BinOp::Sub => x.checked_sub(y),
                BinOp::Mul => x.checked_mul(y),
                // checked_div returns None for /0 and for MIN / -1.
                BinOp::Div => x.checked_div(y),
            }
        }
    }
}

// Alternative approaches:
// * Pratt parsing / precedence climbing: one function with a `min_prec`
//   parameter instead of one function per level — scales better to many
//   operators. Look up "Simple but Powerful Pratt Parsing" (matklad).
// * A `Peekable<Iterator<Item = Token>>` cursor instead of slices: same idea,
//   slices just make the lookahead visible in the patterns.

#[cfg(test)]
mod tests {
    use super::*;
    use Token::*;

    fn calc(src: &str) -> Option<i64> {
        eval(&parse(src).ok()?, &[("x", 10), ("y", -2)])
    }

    #[test]
    fn tokenize_basic() {
        assert_eq!(
            tokenize("12+ x_1*(3)").unwrap(),
            vec![
                Num(12),
                Plus,
                Ident("x_1".into()),
                Star,
                LParen,
                Num(3),
                RParen
            ]
        );
        assert_eq!(tokenize("").unwrap(), vec![]);
        assert_eq!(tokenize(" \t\n ").unwrap(), vec![]);
        assert_eq!(tokenize("a-/b").unwrap(), vec![Ident("a".into()), Minus, Slash, Ident("b".into())]);
    }

    #[test]
    fn tokenize_errors() {
        assert_eq!(tokenize("1 % 2"), Err(ParseError::BadChar('%', 2)));
        assert_eq!(tokenize("ab é"), Err(ParseError::BadChar('é', 3)));
        assert_eq!(tokenize("99999999999999999999"), Err(ParseError::NumberTooBig));
        assert_eq!(tokenize("9223372036854775807").unwrap(), vec![Num(i64::MAX)]);
    }

    #[test]
    fn precedence_and_associativity() {
        assert_eq!(calc("1 + 2 * 3"), Some(7));
        assert_eq!(calc("(1 + 2) * 3"), Some(9));
        assert_eq!(calc("2 - 3 - 4"), Some(-5));
        assert_eq!(calc("100 / 10 / 5"), Some(2));
        assert_eq!(calc("8 / 2 * 4"), Some(16));
        assert_eq!(calc("2 * 3 + 4 * 5"), Some(26));
    }

    #[test]
    fn unary_minus() {
        assert_eq!(calc("-2 * -3"), Some(6));
        assert_eq!(calc("--5"), Some(5));
        assert_eq!(calc("-(1 + 2)"), Some(-3));
        assert_eq!(calc("1 - -1"), Some(2));
        assert_eq!(calc("-x"), Some(-10));
    }

    #[test]
    fn variables() {
        assert_eq!(calc("x * y + 1"), Some(-19));
        assert_eq!(calc("z"), None);
    }

    #[test]
    fn tree_shape() {
        assert_eq!(
            parse("1 - 2 - 3").unwrap(),
            Expr::Bin(
                BinOp::Sub,
                Box::new(Expr::Bin(BinOp::Sub, Box::new(Expr::Num(1)), Box::new(Expr::Num(2)))),
                Box::new(Expr::Num(3)),
            )
        );
        assert_eq!(
            parse("-a").unwrap(),
            Expr::Neg(Box::new(Expr::Var("a".into())))
        );
    }

    #[test]
    fn parse_errors() {
        assert_eq!(parse(""), Err(ParseError::UnexpectedEnd));
        assert_eq!(parse("1 +"), Err(ParseError::UnexpectedEnd));
        assert_eq!(parse("(1 + 2"), Err(ParseError::UnexpectedEnd));
        assert_eq!(parse("(1 2)"), Err(ParseError::Unexpected(Num(2))));
        assert_eq!(parse("1 2"), Err(ParseError::Trailing(Num(2))));
        assert_eq!(parse("1 + 2)"), Err(ParseError::Trailing(RParen)));
        assert_eq!(parse("* 3"), Err(ParseError::Unexpected(Star)));
        assert_eq!(parse("()"), Err(ParseError::Unexpected(RParen)));
        assert_eq!(parse("1 $"), Err(ParseError::BadChar('$', 2)));
    }

    #[test]
    fn partial_parse_returns_rest() {
        let toks = tokenize("1 + 2 ) * 3").unwrap();
        let (e, rest) = parse_expr(&toks).unwrap();
        assert_eq!(eval(&e, &[]), Some(3));
        assert_eq!(rest, &[RParen, Star, Num(3)]);
    }

    #[test]
    fn eval_failures() {
        assert_eq!(calc("1 / 0"), None);
        assert_eq!(calc("9223372036854775807 + 1"), None);
        assert_eq!(calc("-9223372036854775807 - 1"), Some(i64::MIN));
        assert_eq!(calc("(-9223372036854775807 - 1) / -1"), None);
    }
}
