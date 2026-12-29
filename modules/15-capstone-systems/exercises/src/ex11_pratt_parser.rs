//! # ex11 — Pratt parser: tokens → AST (capstone 4, stage 2)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** parse the `calc` language (see ex10) into an AST, handling precedence and
//! associativity with **binding powers** instead of one grammar rule per precedence level.
//!
//! ```text
//!   operator          (left bp, right bp)   associativity
//!   ||                (1, 2)                left
//!   &&                (3, 4)                left
//!   == !=             (5, 6)                left
//!   < <= > >=         (7, 8)                left
//!   + -               (9, 10)               left
//!   * / %             (11, 12)              left
//!   ^                 (14, 13)              RIGHT  (2^3^2 = 2^(3^2))
//!   prefix - !        (_, 13)               so -2^2 = -(2^2) but -a*b = (-a)*b
//! ```
//!
//! The whole algorithm:
//!
//! ```text
//!   parse_expr(min_bp):
//!       lhs = parse_prefix()          // literal, variable, (expr), -expr, !expr, if, {block}
//!       loop:
//!           op = peek; if op is not infix: break
//!           (l_bp, r_bp) = infix_bp(op)
//!           if l_bp < min_bp: break    // op binds weaker than our caller: let caller have it
//!           advance
//!           rhs = parse_expr(r_bp)
//!           lhs = Binary(op, lhs, rhs)
//!       return lhs
//! ```
//!
//! Grammar around expressions:
//!
//! ```text
//!   program := body EOF
//!   block   := "{" body "}"
//!   body    := stmt* expr                      (a body always ends with a value)
//!   stmt    := "let" IDENT "=" expr ";"
//!            | IDENT "=" expr ";"             (assignment; needs 2-token lookahead)
//!            | expr ";"
//!   if      := "if" expr block "else" (block | if)
//! ```
//!
//! `Display` for `Expr` prints a fully parenthesized S-expression, which makes precedence
//! visible in tests: `1 + 2 * 3` → `(+ 1 (* 2 3))`.
//!
//! **Concepts:** recursive descent + Pratt loop, `Box<Expr>` for recursive enums (an enum
//! cannot contain itself by value: E0072), `From<LexError>` for `?`, peeking with an index,
//! error values that carry position and expectation.
//!
//! **Hints (progressive):**
//! 1. `Parser { tokens: Vec<Token>, pos: usize }` with `peek()`, `peek_at(n)`, `advance()`,
//!    and `expect(kind, what) -> Result<Token, ParseError>`.
//! 2. `infix_bp(&TokenKind) -> Option<(u8, u8, BinOp)>` keeps the table in one place.
//! 3. In `body`, an expression followed by `;` is a statement; an expression followed by
//!    anything else must be the final value.
//!
//! **Run:** `cargo test -p m15-exercises ex11`

use crate::ex10_lexer::{LexError, Token, TokenKind, tokenize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        todo!()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Int(i64),
    Bool(bool),
    Var(String),
    Unary {
        op: UnOp,
        rhs: Box<Expr>,
    },
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        else_: Box<Expr>,
    },
    Block(Body),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Let { name: String, value: Expr },
    Assign { name: String, value: Expr },
    Expr(Expr),
}

/// A sequence of statements followed by a result expression. Used for blocks and programs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    pub stmts: Vec<Stmt>,
    pub result: Box<Expr>,
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Int(n) => write!(f, "{n}"),
            Expr::Bool(b) => write!(f, "{b}"),
            Expr::Var(v) => f.write_str(v),
            Expr::Unary { op, rhs } => {
                let s = match op {
                    UnOp::Neg => "-",
                    UnOp::Not => "!",
                };
                write!(f, "({s} {rhs})")
            }
            Expr::Binary { op, lhs, rhs } => write!(f, "({} {lhs} {rhs})", op.symbol()),
            Expr::If { cond, then, else_ } => write!(f, "(if {cond} {then} {else_})"),
            Expr::Block(body) => {
                f.write_str("{")?;
                for s in &body.stmts {
                    match s {
                        Stmt::Let { name, value } => write!(f, "let {name} = {value}; ")?,
                        Stmt::Assign { name, value } => write!(f, "{name} = {value}; ")?,
                        Stmt::Expr(e) => write!(f, "{e}; ")?,
                    }
                }
                write!(f, "{}}}", body.result)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Lex(LexError),
    /// `expected` describes what the parser wanted, e.g. `"expression"` or `"')'"`.
    Unexpected {
        found: TokenKind,
        pos: usize,
        expected: &'static str,
    },
}

impl From<LexError> for ParseError {
    fn from(e: LexError) -> Self {
        ParseError::Lex(e)
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Lex(e) => write!(f, "{e}"),
            ParseError::Unexpected {
                found,
                pos,
                expected,
            } => {
                write!(f, "expected {expected} at {pos}, found {found:?}")
            }
        }
    }
}

impl std::error::Error for ParseError {}

const PREFIX_BP: u8 = 13;

fn infix_bp(kind: &TokenKind) -> Option<(u8, u8, BinOp)> {
    todo!()
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &TokenKind {
        todo!()
    }

    fn peek_at(&self, n: usize) -> &TokenKind {
        todo!()
    }

    fn advance(&mut self) -> Token {
        todo!()
    }

    fn error(&self, expected: &'static str) -> ParseError {
        todo!()
    }

    fn expect(&mut self, kind: TokenKind, expected: &'static str) -> Result<Token, ParseError> {
        todo!()
    }

    fn ident(&mut self) -> Result<String, ParseError> {
        todo!()
    }

    fn expr(&mut self, min_bp: u8) -> Result<Expr, ParseError> {
        todo!()
    }

    fn prefix(&mut self) -> Result<Expr, ParseError> {
        todo!()
    }

    /// After `if` has been consumed.
    fn if_rest(&mut self) -> Result<Expr, ParseError> {
        todo!()
    }

    /// After `{` has been consumed.
    fn block_rest(&mut self) -> Result<Expr, ParseError> {
        todo!()
    }

    fn body(&mut self) -> Result<Body, ParseError> {
        todo!()
    }
}

/// Parses a single expression that must span the whole input.
pub fn parse_expr(src: &str) -> Result<Expr, ParseError> {
    todo!()
}

/// Parses a whole program: `stmt* expr EOF`.
pub fn parse_program(src: &str) -> Result<Body, ParseError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sx(src: &str) -> String {
        parse_expr(src).unwrap().to_string()
    }

    #[test]
    fn atoms() {
        assert_eq!(sx("42"), "42");
        assert_eq!(sx("true"), "true");
        assert_eq!(sx("x"), "x");
        assert_eq!(sx("(((7)))"), "7");
    }

    #[test]
    fn precedence() {
        assert_eq!(sx("1 + 2 * 3"), "(+ 1 (* 2 3))");
        assert_eq!(sx("1 * 2 + 3"), "(+ (* 1 2) 3)");
        assert_eq!(sx("(1 + 2) * 3"), "(* (+ 1 2) 3)");
        assert_eq!(sx("1 + 2 < 3 * 4"), "(< (+ 1 2) (* 3 4))");
        assert_eq!(sx("a < b == c > d"), "(== (< a b) (> c d))");
        assert_eq!(sx("a || b && c"), "(|| a (&& b c))");
        assert_eq!(sx("a == b && c != d || e"), "(|| (&& (== a b) (!= c d)) e)");
    }

    #[test]
    fn left_associativity() {
        assert_eq!(sx("1 - 2 - 3"), "(- (- 1 2) 3)");
        assert_eq!(sx("8 / 4 / 2"), "(/ (/ 8 4) 2)");
        assert_eq!(sx("a % b * c"), "(* (% a b) c)");
    }

    #[test]
    fn power_is_right_associative_and_binds_tighter_than_prefix() {
        assert_eq!(sx("2 ^ 3 ^ 2"), "(^ 2 (^ 3 2))");
        assert_eq!(sx("-2 ^ 2"), "(- (^ 2 2))");
        assert_eq!(sx("2 ^ -1"), "(^ 2 (- 1))");
        assert_eq!(sx("2 * 3 ^ 2"), "(* 2 (^ 3 2))");
    }

    #[test]
    fn prefix_operators() {
        assert_eq!(sx("-a * b"), "(* (- a) b)");
        assert_eq!(sx("--1"), "(- (- 1))");
        assert_eq!(sx("!a && b"), "(&& (! a) b)");
        assert_eq!(sx("!(a && b)"), "(! (&& a b))");
        assert_eq!(sx("1 - -1"), "(- 1 (- 1))");
    }

    #[test]
    fn if_and_blocks() {
        assert_eq!(sx("if a { 1 } else { 2 }"), "(if a {1} {2})");
        assert_eq!(
            sx("if a { 1 } else if b { 2 } else { 3 }"),
            "(if a {1} (if b {2} {3}))"
        );
        assert_eq!(
            sx("1 + if c { 2 } else { 3 } * 4"),
            "(+ 1 (* (if c {2} {3}) 4))"
        );
        assert_eq!(
            sx("{ let x = 1; x = x + 1; x; x * 2 }"),
            "{let x = 1; x = (+ x 1); x; (* x 2)}"
        );
    }

    #[test]
    fn program_statements() {
        let p = parse_program("let x = 1;\nlet y = x + 2;\ny = y * 3;\ny").unwrap();
        assert_eq!(p.stmts.len(), 3);
        assert_eq!(
            p.stmts[0],
            Stmt::Let {
                name: "x".into(),
                value: Expr::Int(1)
            }
        );
        assert!(matches!(&p.stmts[2], Stmt::Assign { name, .. } if name == "y"));
        assert_eq!(*p.result, Expr::Var("y".into()));
    }

    #[test]
    fn equality_is_not_assignment() {
        let p = parse_program("x == 1").unwrap();
        assert!(p.stmts.is_empty());
        assert_eq!(p.result.to_string(), "(== x 1)");
    }

    fn err(src: &str) -> ParseError {
        parse_program(src).unwrap_err()
    }

    #[test]
    fn error_positions_and_expectations() {
        assert_eq!(
            err("1 +"),
            ParseError::Unexpected {
                found: TokenKind::Eof,
                pos: 3,
                expected: "expression"
            }
        );
        assert_eq!(
            err("(1 + 2"),
            ParseError::Unexpected {
                found: TokenKind::Eof,
                pos: 6,
                expected: "')'"
            }
        );
        assert_eq!(
            err("let = 5; 1"),
            ParseError::Unexpected {
                found: TokenKind::Assign,
                pos: 4,
                expected: "identifier"
            }
        );
        assert_eq!(
            err("let x = 5 x"),
            ParseError::Unexpected {
                found: TokenKind::Ident("x".into()),
                pos: 10,
                expected: "';'"
            }
        );
        assert_eq!(
            err("if a { 1 }"),
            ParseError::Unexpected {
                found: TokenKind::Eof,
                pos: 10,
                expected: "'else'"
            }
        );
        assert_eq!(
            err("1 2"),
            ParseError::Unexpected {
                found: TokenKind::Int(2),
                pos: 2,
                expected: "end of input"
            }
        );
        assert_eq!(
            err("let x = 1;"),
            ParseError::Unexpected {
                found: TokenKind::Eof,
                pos: 10,
                expected: "expression"
            }
        );
        assert_eq!(
            err(") + 1"),
            ParseError::Unexpected {
                found: TokenKind::RParen,
                pos: 0,
                expected: "expression"
            }
        );
    }

    #[test]
    fn lex_errors_propagate() {
        assert!(matches!(
            err("1 # 2"),
            ParseError::Lex(LexError::UnexpectedChar { ch: '#', .. })
        ));
        assert_eq!(
            err("1 +").to_string(),
            "expected expression at 3, found Eof"
        );
    }

    #[test]
    fn deep_nesting_ok() {
        let src = format!("{}1{}", "(".repeat(200), ")".repeat(200));
        assert_eq!(sx(&src), "1");
    }
}
