//! # ex10 — Lexer for the `calc` language (capstone 4, stage 1)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** turn source text into a `Vec<Token>` ending with `Eof`. The language (used by
//! ex10–ex13) is a small expression-oriented language:
//!
//! ```text
//!   // comments run to end of line
//!   let x = 2 + 3 * 4;
//!   let big = x ^ 2 >= 100 && !false;
//!   x = x - 1;
//!   if big { x % 7 } else { -x }
//! ```
//!
//! Tokens: integer literals, identifiers (`[A-Za-z_][A-Za-z0-9_]*`), keywords `let if else
//! true false`, operators `+ - * / % ^ ! == != < <= > >= && || =`, and `( ) { } ;`.
//! Each token records the **byte offset** where it starts, for error messages.
//!
//! **Concepts:** a cursor over `&[u8]` (all syntax is ASCII, so byte indexing is safe and
//! fast; non-ASCII chars are only legal inside comments), maximal munch (`<=` not `<` `=`),
//! keyword lookup after scanning an identifier, overflow-checked literal parsing.
//!
//! **Hints (progressive):**
//! 1. Loop: skip whitespace and `//` comments; record `start`; `match` on the current byte.
//! 2. Two-char operators: look at `peek(1)`; `&` and `|` are only valid doubled.
//! 3. Integers: scan digits, then `src[start..i].parse::<i64>()`; failure means overflow.
//! 4. For an unexpected character, decode the real `char` at `start`
//!    (`src[start..].chars().next()`) so the error shows `'é'`, not a byte.
//!
//! **Run:** `cargo test -p m15-exercises ex10`

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Int(i64),
    Ident(String),
    Let,
    If,
    Else,
    True,
    False,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Bang,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Assign,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Semi,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    /// Byte offset of the first character of the token in the source.
    pub pos: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexError {
    UnexpectedChar { ch: char, pos: usize },
    IntOverflow { pos: usize },
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LexError::UnexpectedChar { ch, pos } => {
                write!(f, "unexpected character {ch:?} at {pos}")
            }
            LexError::IntOverflow { pos } => {
                write!(f, "integer literal at {pos} does not fit in i64")
            }
        }
    }
}

impl std::error::Error for LexError {}

pub fn tokenize(src: &str) -> Result<Vec<Token>, LexError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use TokenKind::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        tokenize(src).unwrap().into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn empty_and_whitespace() {
        assert_eq!(kinds(""), vec![Eof]);
        assert_eq!(kinds("  \n\t "), vec![Eof]);
    }

    #[test]
    fn integers_and_identifiers() {
        assert_eq!(
            kinds("42 x foo_bar1 _y"),
            vec![
                Int(42),
                Ident("x".into()),
                Ident("foo_bar1".into()),
                Ident("_y".into()),
                Eof
            ]
        );
    }

    #[test]
    fn keywords_vs_identifiers() {
        assert_eq!(
            kinds("let if else true false lets iffy"),
            vec![
                Let,
                If,
                Else,
                True,
                False,
                Ident("lets".into()),
                Ident("iffy".into()),
                Eof
            ]
        );
    }

    #[test]
    fn operators_maximal_munch() {
        assert_eq!(
            kinds("+ - * / % ^ ! != == = < <= > >= && ||"),
            vec![
                Plus, Minus, Star, Slash, Percent, Caret, Bang, NotEq, EqEq, Assign, Lt, Le, Gt,
                Ge, AndAnd, OrOr, Eof
            ]
        );
        assert_eq!(
            kinds("a<=b"),
            vec![Ident("a".into()), Le, Ident("b".into()), Eof]
        );
        assert_eq!(kinds("!!x"), vec![Bang, Bang, Ident("x".into()), Eof]);
    }

    #[test]
    fn punctuation_and_no_spaces() {
        assert_eq!(
            kinds("let x=(1+2);{x}"),
            vec![
                Let,
                Ident("x".into()),
                Assign,
                LParen,
                Int(1),
                Plus,
                Int(2),
                RParen,
                Semi,
                LBrace,
                Ident("x".into()),
                RBrace,
                Eof
            ]
        );
    }

    #[test]
    fn negative_numbers_are_two_tokens() {
        assert_eq!(kinds("-5"), vec![Minus, Int(5), Eof]);
    }

    #[test]
    fn comments_are_skipped() {
        assert_eq!(
            kinds("1 // one\n// whole line é\n2"),
            vec![Int(1), Int(2), Eof]
        );
        assert_eq!(kinds("1 / 2"), vec![Int(1), Slash, Int(2), Eof]);
        assert_eq!(kinds("// only a comment"), vec![Eof]);
    }

    #[test]
    fn positions_are_byte_offsets() {
        let toks = tokenize("let  ab = 10;").unwrap();
        let pos: Vec<usize> = toks.iter().map(|t| t.pos).collect();
        assert_eq!(pos, vec![0, 5, 8, 10, 12, 13]);
    }

    #[test]
    fn errors() {
        assert_eq!(
            tokenize("1 $ 2"),
            Err(LexError::UnexpectedChar { ch: '$', pos: 2 })
        );
        assert_eq!(
            tokenize("a & b"),
            Err(LexError::UnexpectedChar { ch: '&', pos: 2 })
        );
        assert_eq!(
            tokenize("x | y"),
            Err(LexError::UnexpectedChar { ch: '|', pos: 2 })
        );
        assert_eq!(
            tokenize("x = é"),
            Err(LexError::UnexpectedChar { ch: 'é', pos: 4 })
        );
        assert_eq!(
            tokenize("9223372036854775807"),
            Ok(vec![
                Token {
                    kind: Int(i64::MAX),
                    pos: 0
                },
                Token { kind: Eof, pos: 19 }
            ])
        );
        assert_eq!(
            tokenize(" 9223372036854775808"),
            Err(LexError::IntOverflow { pos: 1 })
        );
    }
}
