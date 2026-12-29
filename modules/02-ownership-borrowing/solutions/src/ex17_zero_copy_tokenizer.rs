//! # ex17 — A zero-copy tokenizer ★★★★
//!
//! **Goal:** turn source text into tokens that *borrow* from the source: every
//! identifier, number and string token is a `&str` slice of the input — no `String`s.
//! This is how fast parsers (serde_json's borrowed mode, `syn`, compilers) avoid
//! allocating per token. The type `Token<'a>` says: "a token cannot outlive the
//! source text it points into" (struct/enum lifetimes are previewed here; module 07).
//!
//! **Lexical rules:**
//! * ASCII whitespace is skipped.
//! * Identifier: `[A-Za-z_][A-Za-z0-9_]*`.
//! * Number: `[0-9]+` optionally followed by `.` and `[0-9]+` (`"3."` lexes as `3` then
//!   `Punct('.')`, which is an error since `.` is not a valid punct — see below).
//! * String: `"` ... `"` with no escapes; may contain any UTF-8 except `"`. The token
//!   holds the contents *without* quotes. Unterminated => `LexError` at the opening quote.
//! * Punct: one of `+ - * / = ( ) { } [ ] ; , < > !`.
//! * Anything else => `LexError { pos, msg: "unexpected character" }` where `pos` is
//!   the byte offset.
//!
//! Also: `parse_query("a=1&b=&c")` -> `[("a","1"), ("b",""), ("c","")]`, skipping empty
//! segments — again, all borrowed.
//!
//! **Hints:**
//! 1. Work on `let bytes = src.as_bytes();` with an index `i`. Every token boundary
//!    you slice at is next to an ASCII byte, hence always a char boundary.
//! 2. A helper `fn take_while(bytes: &[u8], start: usize, f: impl Fn(u8) -> bool) -> usize`
//!    returning the end index keeps the main loop short.
//! 3. For strings, search for the closing quote with `src[i + 1..].find('"')`.
//! 4. Non-ASCII outside a string: report the position of its first byte.
//!
//! Run: `cargo test -p m02-exercises ex17`

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Token<'a> {
    Ident(&'a str),
    Number(&'a str),
    Str(&'a str),
    Punct(char),
}

#[derive(Debug, PartialEq, Eq)]
pub struct LexError {
    pub pos: usize,
    pub msg: &'static str,
}

const PUNCT: &[u8] = b"+-*/=(){}[];,<>!";

/// End index of the run starting at `start` whose bytes satisfy `f`.
fn take_while(bytes: &[u8], start: usize, f: impl Fn(u8) -> bool) -> usize {
    bytes[start..]
        .iter()
        .position(|&b| !f(b))
        .map_or(bytes.len(), |off| start + off)
}

pub fn tokenize(src: &str) -> Result<Vec<Token<'_>>, LexError> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
        } else if b.is_ascii_alphabetic() || b == b'_' {
            let end = take_while(bytes, i, |c| c.is_ascii_alphanumeric() || c == b'_');
            tokens.push(Token::Ident(&src[i..end])); // O(1): a (ptr, len) pair
            i = end;
        } else if b.is_ascii_digit() {
            let mut end = take_while(bytes, i, |c| c.is_ascii_digit());
            // Fractional part only if a digit follows the dot.
            if bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_digit) {
                end = take_while(bytes, end + 1, |c| c.is_ascii_digit());
            }
            tokens.push(Token::Number(&src[i..end]));
            i = end;
        } else if b == b'"' {
            // `find` works on the &str, so multi-byte contents are handled correctly.
            let Some(len) = src[i + 1..].find('"') else {
                return Err(LexError { pos: i, msg: "unterminated string" });
            };
            tokens.push(Token::Str(&src[i + 1..i + 1 + len]));
            i += len + 2; // contents + both quotes
        } else if PUNCT.contains(&b) {
            tokens.push(Token::Punct(char::from(b)));
            i += 1;
        } else {
            return Err(LexError { pos: i, msg: "unexpected character" });
        }
    }
    Ok(tokens)
}

/// Parse `k=v&k2=v2` into borrowed pairs. A segment without `=` has an empty value.
pub fn parse_query(q: &str) -> Vec<(&str, &str)> {
    q.split('&')
        .filter(|seg| !seg.is_empty())
        .map(|seg| seg.split_once('=').unwrap_or((seg, "")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::Token::*;
    use super::*;

    #[test]
    fn simple_statement() {
        let src = "let x_1 = 42 + y;";
        assert_eq!(
            tokenize(src).unwrap(),
            [
                Ident("let"),
                Ident("x_1"),
                Punct('='),
                Number("42"),
                Punct('+'),
                Ident("y"),
                Punct(';')
            ]
        );
    }

    #[test]
    fn tokens_borrow_from_source() {
        let src = String::from("alpha \"beta\" 7");
        let toks = tokenize(&src).unwrap();
        let range = src.as_bytes().as_ptr_range();
        for t in &toks {
            if let Ident(s) | Number(s) | Str(s) = t {
                assert!(range.contains(&s.as_ptr()), "{t:?} must point into src");
            }
        }
        assert_eq!(toks[1], Str("beta"));
    }

    #[test]
    fn numbers_with_fraction() {
        assert_eq!(tokenize("3.14").unwrap(), [Number("3.14")]);
        assert_eq!(tokenize("10 0.5").unwrap(), [Number("10"), Number("0.5")]);
        assert_eq!(
            tokenize("3.").unwrap_err(),
            LexError { pos: 1, msg: "unexpected character" }
        );
        assert_eq!(tokenize("1x").unwrap(), [Number("1"), Ident("x")]);
    }

    #[test]
    fn strings_with_unicode_and_empty() {
        assert_eq!(
            tokenize("print(\"héllo 🦀\", \"\")").unwrap(),
            [Ident("print"), Punct('('), Str("héllo 🦀"), Punct(','), Str(""), Punct(')')]
        );
    }

    #[test]
    fn errors_report_byte_position() {
        assert_eq!(
            tokenize("a \"open").unwrap_err(),
            LexError { pos: 2, msg: "unterminated string" }
        );
        assert_eq!(
            tokenize("x = é").unwrap_err(),
            LexError { pos: 4, msg: "unexpected character" }
        );
        assert_eq!(
            tokenize("a # b").unwrap_err(),
            LexError { pos: 2, msg: "unexpected character" }
        );
    }

    #[test]
    fn empty_and_whitespace() {
        assert_eq!(tokenize("").unwrap(), []);
        assert_eq!(tokenize(" \n\t ").unwrap(), []);
    }

    #[test]
    fn all_punct() {
        let toks = tokenize("+-*/=(){}[];,<>!").unwrap();
        assert_eq!(toks.len(), 16);
        assert!(toks.iter().all(|t| matches!(t, Punct(_))));
    }

    #[test]
    fn query_parsing() {
        assert_eq!(
            parse_query("a=1&b=&c&&d=x=y"),
            [("a", "1"), ("b", ""), ("c", ""), ("d", "x=y")]
        );
        assert!(parse_query("").is_empty());
        let q = String::from("k=v");
        let pairs = parse_query(&q);
        assert_eq!(pairs[0].1.as_ptr(), q[2..].as_ptr());
    }
}
