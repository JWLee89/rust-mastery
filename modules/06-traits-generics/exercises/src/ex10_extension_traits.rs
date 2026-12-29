//! # ex10 — Extension traits (on `str` and on every iterator)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** Add methods to types you don't own. `StrExt` adds helpers to `str`; `StatsExt` adds
//! `mean()`/`variance()` to **every** iterator of `f64` via a blanket impl, the way `itertools`
//! extends `Iterator`.
//!
//! **Concepts:** extension-trait pattern, implementing your trait for a foreign type (allowed:
//! the trait is local), implementing for unsized `str` (so it works on `&str`, `String` via deref,
//! `Box<str>`...), blanket impls `impl<I: Iterator<Item = f64>> StatsExt for I {}`, supertraits
//! (`StatsExt: Iterator`), "trait must be in scope to call its methods".
//!
//! **Hints (progressive):**
//! 1. `impl StrExt for str` (not `&str`): method-call autoref makes `"x".shout()` and
//!    `String::from("x").shout()` both work.
//! 2. `truncate_ellipsis` must count **chars**, not bytes, and never split a UTF-8 sequence.
//!    `char_indices().nth(max)` gives you the byte offset of the cut.
//! 3. For `StatsExt`, put the logic in *default* methods and make the blanket impl body empty.
//!    The supertrait `Iterator<Item = f64>` lets default methods call `self.fold(..)`.
//! 4. Default methods that take `self` by value need `Self: Sized`; make it a supertrait bound.
//!
//! **Run:** `cargo test -p m06-exercises ex10`

pub trait StrExt {
    /// Palindrome check over ASCII alphanumerics only, ignoring case:
    /// `"A man, a plan, a canal: Panama"` -> true. Empty / no alphanumerics -> true.
    fn is_alnum_palindrome(&self) -> bool;

    /// Keep at most `max` chars; if anything was cut, append `"…"` (U+2026) *after* the kept part.
    fn truncate_ellipsis(&self, max: usize) -> String;

    /// `"hello world"` -> `"Hello World"`: uppercase the first char of each whitespace-separated
    /// word, keep the rest as is, join with single spaces.
    fn title_case(&self) -> String;
}

impl StrExt for str {
    fn is_alnum_palindrome(&self) -> bool {
        todo!()
    }

    fn truncate_ellipsis(&self, max: usize) -> String {
        todo!()
    }

    fn title_case(&self) -> String {
        todo!()
    }
}

/// Statistics on any iterator of `f64`. The supertrait gives default methods access to
/// `Iterator` methods; `Sized` lets them take `self` by value.
pub trait StatsExt: Iterator<Item = f64> + Sized {
    /// Arithmetic mean; `None` for an empty iterator. Single pass.
    fn mean(self) -> Option<f64> {
        todo!()
    }

    /// Population variance; `None` if empty. Single pass using Welford's algorithm
    /// (numerically stable; the naive `E[x²] - E[x]²` cancels catastrophically).
    fn variance(self) -> Option<f64> {
        todo!()
    }
}

impl<I: Iterator<Item = f64>> StatsExt for I {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palindromes() {
        assert!("A man, a plan, a canal: Panama".is_alnum_palindrome());
        assert!("racecar".is_alnum_palindrome());
        assert!("".is_alnum_palindrome());
        assert!("!!!".is_alnum_palindrome());
        assert!("No 'x' in Nixon".is_alnum_palindrome());
        assert!(!"rust".is_alnum_palindrome());
        assert!(!"ab1".is_alnum_palindrome());
    }

    #[test]
    fn works_on_string_and_box_str_via_deref() {
        let s = String::from("Abba");
        assert!(s.is_alnum_palindrome());
        let b: Box<str> = "xyz".into();
        assert_eq!(b.truncate_ellipsis(2), "xy…");
    }

    #[test]
    fn truncate_counts_chars_not_bytes() {
        assert_eq!("hello".truncate_ellipsis(10), "hello");
        assert_eq!("hello".truncate_ellipsis(5), "hello");
        assert_eq!("hello".truncate_ellipsis(4), "hell…");
        assert_eq!("héllo wörld".truncate_ellipsis(7), "héllo w…");
        assert_eq!("日本語テキスト".truncate_ellipsis(3), "日本語…");
        assert_eq!("abc".truncate_ellipsis(0), "…");
        assert_eq!("".truncate_ellipsis(0), "");
    }

    #[test]
    fn title_case_words() {
        assert_eq!("hello world".title_case(), "Hello World");
        assert_eq!("  many   spaces here ".title_case(), "Many Spaces Here");
        assert_eq!("éclair ßtraße".title_case(), "Éclair SStraße");
        assert_eq!("".title_case(), "");
        assert_eq!("ALREADY Upper".title_case(), "ALREADY Upper");
    }

    #[test]
    fn mean_on_various_iterators() {
        assert_eq!(vec![1.0, 2.0, 3.0, 4.0].into_iter().mean(), Some(2.5));
        assert_eq!([2.0_f64; 3].iter().copied().mean(), Some(2.0));
        assert_eq!((1..=4).map(f64::from).mean(), Some(2.5));
        assert_eq!(std::iter::empty::<f64>().mean(), None);
    }

    #[test]
    fn variance_is_stable() {
        let v = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        assert!((v.iter().copied().variance().unwrap() - 4.0).abs() < 1e-12);
        assert_eq!(std::iter::once(3.0).variance(), Some(0.0));
        assert_eq!(std::iter::empty().variance(), None);
        // Large offset: naive formula loses all precision here.
        let big = [1e9 + 4.0, 1e9 + 7.0, 1e9 + 13.0, 1e9 + 16.0];
        assert!((big.iter().copied().variance().unwrap() - 22.5).abs() < 1e-6);
    }
}
