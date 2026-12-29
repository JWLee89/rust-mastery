//! # ex06 — `Cow<'a, T>`: allocate only when you must
//!
//! **Difficulty:** ★★
//!
//! **Goal:** write functions that return their input *borrowed* when it needs no
//! change (the common case), and an *owned*, modified copy only when it does. The tests
//! check both the values and which `Cow` variant was produced.
//!
//! **Concepts:** `Cow::Borrowed` / `Cow::Owned`, `Cow<'a, str>` (owned form `String`),
//! `Cow<'a, [T]>` (owned form `Vec<T>`), `Cow::to_mut` (clone on first write),
//! `into_owned`, the scan-first-then-allocate pattern, `impl Into<Cow<..>>` parameters.
//!
//! **Hints:**
//! 1. `escape_html`: find the first byte that needs escaping (`s.find(|c| ...)`). If there's none,
//!    return `Cow::Borrowed(s)`. Otherwise allocate a `String` with some extra capacity, push the
//!    clean prefix `&s[..i]`, then escape the rest char by char.
//! 2. `normalize_whitespace`: the input is already normal if it has no leading/trailing
//!    whitespace, no non-`' '` whitespace, and no double spaces. Otherwise rebuild with
//!    `split_whitespace` and join with single spaces.
//! 3. `clamp_all`: start with `let mut out = Cow::Borrowed(v);` and on the first out-of-range
//!    element call `out.to_mut()[i] = ...`. `to_mut` clones the slice into a `Vec` exactly once.
//! 4. `Name::new(impl Into<Cow<'a, str>>)` accepts both `&'a str` and `String`.
//!
//! **Run:** `cargo test -p m08-exercises ex06`

use std::borrow::Cow;

fn needs_escape(c: char) -> bool {
    matches!(c, '&' | '<' | '>' | '"' | '\'')
}

/// Escapes `& < > " '` as `&amp; &lt; &gt; &quot; &#39;`.
/// Returns `Cow::Borrowed` when nothing needed escaping.
pub fn escape_html(s: &str) -> Cow<'_, str> {
    // Scan first: most real-world strings contain nothing to escape, and for those this
    // function costs one pass and zero allocations.
    let Some(first) = s.find(needs_escape) else {
        return Cow::Borrowed(s);
    };
    // Guess a little growth so typical inputs need one allocation, not several.
    let mut out = String::with_capacity(s.len() + s.len() / 8 + 8);
    out.push_str(&s[..first]);
    for c in s[first..].chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// Collapses every run of whitespace into one ASCII space and trims both ends.
/// Returns `Cow::Borrowed` when the input is already normalized.
pub fn normalize_whitespace(s: &str) -> Cow<'_, str> {
    let already_normal = !s.starts_with(char::is_whitespace)
        && !s.ends_with(char::is_whitespace)
        && !s.contains("  ")
        && !s.chars().any(|c| c.is_whitespace() && c != ' ');
    if already_normal {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    for (i, word) in s.split_whitespace().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(word);
    }
    Cow::Owned(out)
}

/// Clamps every element into `lo..=hi`. Clones the slice only if some element is out of range,
/// and at most once.
pub fn clamp_all(v: &[i32], lo: i32, hi: i32) -> Cow<'_, [i32]> {
    let mut out = Cow::Borrowed(v);
    for (i, &x) in v.iter().enumerate() {
        let c = x.clamp(lo, hi);
        if c != x {
            // First call: clones `v` into a `Vec<i32>` and switches to `Owned`.
            // Later calls: already owned, so just returns `&mut Vec<i32>`.
            out.to_mut()[i] = c;
        }
    }
    out
}

/// Ensures a path-like string ends with `/`. Takes `Cow` *in*, so a caller that already owns
/// a `String` can hand it over and we can push onto it without a second allocation.
pub fn with_trailing_slash(p: Cow<'_, str>) -> Cow<'_, str> {
    if p.ends_with('/') {
        p
    } else {
        let mut s = p.into_owned(); // free if `p` was already `Owned`
        s.push('/');
        Cow::Owned(s)
    }
}

/// A struct that can hold either a borrowed or an owned name, decided by the caller.
#[derive(Debug, Clone, PartialEq)]
pub struct Name<'a> {
    pub value: Cow<'a, str>,
}

impl<'a> Name<'a> {
    pub fn new(value: impl Into<Cow<'a, str>>) -> Self {
        // `&'a str: Into<Cow<'a, str>>` (→ Borrowed) and `String: Into<Cow<'a, str>>` (→ Owned).
        Name { value: value.into() }
    }

    pub fn is_borrowed(&self) -> bool {
        matches!(self.value, Cow::Borrowed(_))
    }

    /// Detaches from any borrowed data, so the result can outlive the input.
    pub fn into_static(self) -> Name<'static> {
        Name { value: Cow::Owned(self.value.into_owned()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `clippy::ptr_arg` normally says "take `&T`, not `&Cow<T>`". Here we must see the variant.
    #[allow(clippy::ptr_arg)]
    fn is_borrowed<T: ?Sized + ToOwned>(c: &Cow<'_, T>) -> bool {
        matches!(c, Cow::Borrowed(_))
    }

    #[test]
    fn escape_clean_input_borrows() {
        let s = "hello world";
        let out = escape_html(s);
        assert!(is_borrowed(&out));
        assert_eq!(out, "hello world");
        // Borrowed means literally the same bytes, same address.
        assert_eq!(out.as_ptr(), s.as_ptr());
        assert!(is_borrowed(&escape_html("")));
    }

    #[test]
    fn escape_dirty_input_owns() {
        let out = escape_html(r#"<a href="x">Tom & Jerry's</a>"#);
        assert!(!is_borrowed(&out));
        assert_eq!(out, "&lt;a href=&quot;x&quot;&gt;Tom &amp; Jerry&#39;s&lt;/a&gt;");
    }

    #[test]
    fn escape_preserves_unicode() {
        assert_eq!(escape_html("héllo <wörld>"), "héllo &lt;wörld&gt;");
        assert!(is_borrowed(&escape_html("日本語")));
    }

    #[test]
    fn normalize_cases() {
        assert!(is_borrowed(&normalize_whitespace("a b c")));
        assert!(is_borrowed(&normalize_whitespace("")));
        assert_eq!(normalize_whitespace("  a   b\tc\n"), "a b c");
        assert_eq!(normalize_whitespace("a\tb"), "a b");
        assert!(!is_borrowed(&normalize_whitespace("a\tb")));
        assert_eq!(normalize_whitespace("   "), "");
    }

    #[test]
    fn clamp_borrows_when_in_range() {
        let v = [1, 2, 3];
        let out = clamp_all(&v, 0, 10);
        assert!(is_borrowed(&out));
        assert_eq!(&*out, &[1, 2, 3]);
    }

    #[test]
    fn clamp_owns_when_needed() {
        let v = [-5, 2, 99, 7];
        let out = clamp_all(&v, 0, 10);
        assert!(!is_borrowed(&out));
        assert_eq!(&*out, &[0, 2, 10, 7]);
        assert_eq!(v, [-5, 2, 99, 7], "input untouched");
    }

    #[test]
    fn trailing_slash_reuses_owned() {
        let out = with_trailing_slash(Cow::Borrowed("a/b/"));
        assert!(is_borrowed(&out));
        let out = with_trailing_slash(Cow::Borrowed("a/b"));
        assert_eq!(out, "a/b/");
        let mut owned = String::with_capacity(32);
        owned.push_str("x/y");
        let ptr = owned.as_ptr();
        let out = with_trailing_slash(Cow::Owned(owned));
        assert_eq!(out, "x/y/");
        assert_eq!(out.as_ptr(), ptr, "should push onto the same buffer");
    }

    #[test]
    fn name_accepts_both() {
        let local = String::from("borrowed");
        let a = Name::new(local.as_str());
        let b = Name::new(String::from("owned"));
        assert!(a.is_borrowed());
        assert!(!b.is_borrowed());
        let c: Name<'static> = a.into_static();
        drop(local);
        assert_eq!(c.value, "borrowed");
    }
}
