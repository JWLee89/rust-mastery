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
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    let peek = |j: usize| bytes.get(j).copied();

    loop {
        // Skip whitespace and comments.
        while let Some(b) = peek(i) {
            if b.is_ascii_whitespace() {
                i += 1;
            } else if b == b'/' && peek(i + 1) == Some(b'/') {
                while peek(i).is_some_and(|c| c != b'\n') {
                    i += 1;
                }
            } else {
                break;
            }
        }
        let start = i;
        let Some(b) = peek(i) else {
            out.push(Token {
                kind: TokenKind::Eof,
                pos: i,
            });
            return Ok(out);
        };

        // Helper for "one char, or two if the next char is `second`".
        let two = |second: u8, double: TokenKind, single: TokenKind| {
            if peek(i + 1) == Some(second) {
                (double, 2)
            } else {
                (single, 1)
            }
        };

        let (kind, len) = match b {
            b'0'..=b'9' => {
                let mut j = i;
                while peek(j).is_some_and(|c| c.is_ascii_digit()) {
                    j += 1;
                }
                let n = src[i..j]
                    .parse::<i64>()
                    .map_err(|_| LexError::IntOverflow { pos: start })?;
                (TokenKind::Int(n), j - i)
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let mut j = i;
                while peek(j).is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
                    j += 1;
                }
                let kind = match &src[i..j] {
                    "let" => TokenKind::Let,
                    "if" => TokenKind::If,
                    "else" => TokenKind::Else,
                    "true" => TokenKind::True,
                    "false" => TokenKind::False,
                    ident => TokenKind::Ident(ident.to_owned()),
                };
                (kind, j - i)
            }
            b'+' => (TokenKind::Plus, 1),
            b'-' => (TokenKind::Minus, 1),
            b'*' => (TokenKind::Star, 1),
            b'/' => (TokenKind::Slash, 1),
            b'%' => (TokenKind::Percent, 1),
            b'^' => (TokenKind::Caret, 1),
            b'(' => (TokenKind::LParen, 1),
            b')' => (TokenKind::RParen, 1),
            b'{' => (TokenKind::LBrace, 1),
            b'}' => (TokenKind::RBrace, 1),
            b';' => (TokenKind::Semi, 1),
            b'!' => two(b'=', TokenKind::NotEq, TokenKind::Bang),
            b'=' => two(b'=', TokenKind::EqEq, TokenKind::Assign),
            b'<' => two(b'=', TokenKind::Le, TokenKind::Lt),
            b'>' => two(b'=', TokenKind::Ge, TokenKind::Gt),
            b'&' if peek(i + 1) == Some(b'&') => (TokenKind::AndAnd, 2),
            b'|' if peek(i + 1) == Some(b'|') => (TokenKind::OrOr, 2),
            _ => {
                // Decode the full char: `b` may be the first byte of a multi-byte UTF-8 char.
                let ch = src[start..].chars().next().expect("not at end");
                return Err(LexError::UnexpectedChar { ch, pos: start });
            }
        };
        out.push(Token { kind, pos: start });
        i += len;
    }
}

// Alternative approaches:
// - An `Iterator<Item = Result<Token, LexError>>` lexer (lazy, no Vec) lets the parser pull
//   tokens on demand; the Vec version is simpler and lets the parser peek arbitrarily far.
// - Zero-copy tokens: `Ident(&'src str)` with a lifetime instead of `String` (Module 07).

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
