//! # ex07 — `StrSplit` with multiple lifetimes (Crust of Rust style)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** re-implement `str::split` twice:
//! - **Part A** `StrSplit<'h, 'd>`: haystack and delimiter are both `&str` with *different*
//!   lifetimes, so items (tied to `'h`) can outlive a temporary delimiter (`'d`).
//! - **Part B** `SplitBy<'h, D: Delimiter>`: generic delimiter (`&str`, `char`, closures...).
//!
//! Semantics must match `str::split`: `"a,b,,c"` -> `["a","b","","c"]`, `""` -> `[""]`,
//! `"a,"` -> `["a",""]`. An EMPTY `&str` delimiter yields the whole haystack once (unlike std).
//!
//! **Concepts:** multiple lifetime parameters and *why* one is not enough (see
//! `broken/b14_strsplit_one_lifetime.rs`), `Option<&'h str>` as "done" state, `as_mut()?`,
//! re-borrowing `&'h str` through `&mut Option<&'h str>`, traits as delimiters.
//!
//! **Hints:**
//! 1. State: `remainder: Option<&'h str>` (`None` = finished) and `delimiter`.
//! 2. `let rest = self.remainder.as_mut()?;` gives `&mut &'h str`. Slicing `&rest[..i]` yields a
//!    `&'h str` (you can copy a shared reference out from behind a `&mut`).
//! 3. Not found -> `self.remainder.take()` returns the tail and marks you done.
//! 4. `until_char(s, c)` builds a LOCAL delimiter (`c.to_string()` or `c.encode_utf8(&mut buf)`)
//!    and returns the first item; only possible because items do not borrow the delimiter.
//!
//! **Run:** `cargo test -p m07-exercises ex07`

// ---------------- Part A ----------------

#[derive(Debug, Clone)]
pub struct StrSplit<'h, 'd> {
    remainder: Option<&'h str>,
    delimiter: &'d str,
}

impl<'h, 'd> StrSplit<'h, 'd> {
    pub fn new(haystack: &'h str, delimiter: &'d str) -> Self {
        StrSplit {
            remainder: Some(haystack),
            delimiter,
        }
    }
}

// Item = &'h str: the delimiter's 'd appears nowhere in the output.
impl<'h> Iterator for StrSplit<'h, '_> {
    type Item = &'h str;

    fn next(&mut self) -> Option<&'h str> {
        let rest = self.remainder.as_mut()?; // rest: &mut &'h str
        if !self.delimiter.is_empty()
            && let Some(i) = rest.find(self.delimiter)
        {
            let item = &rest[..i];
            *rest = &rest[i + self.delimiter.len()..];
            Some(item)
        } else {
            self.remainder.take()
        }
    }
}

/// Everything before the first `c` (or the whole string). The delimiter is a local `String`;
/// with a single shared lifetime this would be E0515 ("returns a value referencing data owned by
/// the current function").
pub fn until_char(s: &str, c: char) -> &str {
    let mut buf = [0u8; 4];
    let delim: &str = c.encode_utf8(&mut buf); // no heap allocation, lives on our stack
    StrSplit::new(s, delim)
        .next()
        .expect("split always yields at least one item")
}

// ---------------- Part B ----------------

/// Something that can locate itself inside a string.
pub trait Delimiter {
    /// Byte range `(start, end)` of the first match in `s`, or `None`.
    fn find_next(&self, s: &str) -> Option<(usize, usize)>;
}

impl Delimiter for &str {
    fn find_next(&self, s: &str) -> Option<(usize, usize)> {
        if self.is_empty() {
            return None;
        }
        s.find(*self).map(|i| (i, i + self.len()))
    }
}

impl Delimiter for char {
    fn find_next(&self, s: &str) -> Option<(usize, usize)> {
        s.char_indices()
            .find(|&(_, c)| c == *self)
            .map(|(i, c)| (i, i + c.len_utf8()))
    }
}

/// Any `Fn(char) -> bool` closure is a delimiter matching one char.
/// Note: this blanket impl does not conflict with `char`/`&str` because neither implements `Fn`.
impl<F: Fn(char) -> bool> Delimiter for F {
    fn find_next(&self, s: &str) -> Option<(usize, usize)> {
        s.char_indices()
            .find(|&(_, c)| self(c))
            .map(|(i, c)| (i, i + c.len_utf8()))
    }
}

#[derive(Debug, Clone)]
pub struct SplitBy<'h, D> {
    remainder: Option<&'h str>,
    delimiter: D,
}

impl<'h, D> SplitBy<'h, D> {
    pub fn new(haystack: &'h str, delimiter: D) -> Self {
        SplitBy {
            remainder: Some(haystack),
            delimiter,
        }
    }
}

impl<'h, D: Delimiter> Iterator for SplitBy<'h, D> {
    type Item = &'h str;

    fn next(&mut self) -> Option<&'h str> {
        let rest = self.remainder.as_mut()?;
        if let Some((start, end)) = self.delimiter.find_next(rest) {
            let item = &rest[..start];
            *rest = &rest[end..];
            Some(item)
        } else {
            self.remainder.take()
        }
    }
}

/// Same as `until_char` but via the generic splitter: no buffer needed, `char` is the delimiter.
pub fn until_char_generic(s: &str, c: char) -> &str {
    SplitBy::new(s, c)
        .next()
        .expect("split always yields at least one item")
}

/// Split on a delimiter string supplied by the caller that may be shorter-lived than `s`.
/// The explicit signature says the output only depends on `'h`.
pub fn until_str<'h>(s: &'h str, delim: &str) -> &'h str {
    StrSplit::new(s, delim)
        .next()
        .expect("split always yields at least one item")
}

// Alternative approaches:
// - Crust of Rust's final version stores `delimiter: D` and uses `D: Delimiter` exactly like
//   Part B; Part A exists to make the two-lifetime lesson explicit.
// - std's `str::split` uses the (unstable to implement) `Pattern` trait — same idea as Delimiter.

#[cfg(test)]
mod tests {
    use super::*;

    fn a(h: &str, d: &str) -> Vec<String> {
        StrSplit::new(h, d).map(String::from).collect()
    }

    #[test]
    fn matches_std_split_semantics() {
        for (h, d) in [
            ("a,b,,c", ","),
            ("", ","),
            ("a,", ","),
            (",a", ","),
            ("no delimiter", ","),
            ("a--b--c", "--"),
            ("ab", "abc"),
        ] {
            let std: Vec<String> = h.split(d).map(String::from).collect();
            assert_eq!(a(h, d), std, "haystack {h:?} delimiter {d:?}");
        }
    }

    #[test]
    fn empty_delimiter_yields_whole_haystack() {
        assert_eq!(a("abc", ""), ["abc"]);
        assert_eq!(SplitBy::new("abc", "").collect::<Vec<_>>(), ["abc"]);
    }

    #[test]
    fn fused_like_behaviour() {
        let mut s = StrSplit::new("x", ",");
        assert_eq!(s.next(), Some("x"));
        assert_eq!(s.next(), None);
        assert_eq!(s.next(), None);
    }

    #[test]
    fn items_outlive_the_delimiter() {
        let hay = String::from("key: value: more");
        let first;
        {
            let delim = String::from(": ");
            first = StrSplit::new(&hay, &delim).next();
        } // delim dropped, item survives because it only borrows `hay`
        assert_eq!(first, Some("key"));
    }

    #[test]
    fn until_char_cases() {
        assert_eq!(until_char("hello world", 'o'), "hell");
        assert_eq!(until_char("hello", 'z'), "hello");
        assert_eq!(until_char("", 'a'), "");
        assert_eq!(until_char("naïve café", 'é'), "naïve caf");
        assert_eq!(until_char_generic("hello world", 'o'), "hell");
        assert_eq!(until_char_generic("naïve café", 'ï'), "na");
    }

    #[test]
    fn until_str_cases() {
        let s = String::from("a::b::c");
        let r;
        {
            let d = String::from("::");
            r = until_str(&s, &d);
        }
        assert_eq!(r, "a");
    }

    #[test]
    fn generic_with_char_str_and_closure() {
        assert_eq!(
            SplitBy::new("a b c", ' ').collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(
            SplitBy::new("a, b, c", ", ").collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(
            SplitBy::new("a1b22c", |c: char| c.is_ascii_digit()).collect::<Vec<_>>(),
            ["a", "b", "", "c"]
        );
        assert_eq!(SplitBy::new("", 'x').collect::<Vec<_>>(), [""]);
    }

    #[test]
    fn generic_multibyte_char_delimiter() {
        assert_eq!(
            SplitBy::new("α→β→γ", '→').collect::<Vec<_>>(),
            ["α", "β", "γ"]
        );
    }
}
