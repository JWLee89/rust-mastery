//! # ex02 — Accept the most general input you can use
//!
//! **Difficulty:** ★ (warmup, refactor-to-idiomatic)
//!
//! **Goal:** each function below was originally written with an over-specific signature (shown in
//! its doc comment). Implement it with the idiomatic signature already given, so callers can pass
//! `&str`, `String`, `&String`, arrays, `Vec`s, slices, `PathBuf`s... without conversions.
//!
//! **Concepts:** `&str` over `&String` and `&[T]` over `&Vec<T>` (clippy `ptr_arg`), `impl
//! AsRef<str>` / `impl AsRef<Path>` for "I only need to look at it", `impl Into<String>` for "I
//! need to own it" (lets callers hand over an existing `String` without a copy), `IntoIterator`
//! for "give me any sequence", and the inner-function trick against monomorphization bloat.
//!
//! **Hints (progressive):**
//! 1. Deref coercion turns `&String` into `&str` and `&Vec<T>` into `&[T]` automatically at call
//!    sites, so the borrowed-slice signatures accept strictly more callers.
//! 2. `impl Into<String>`: call `.into()` once and store the result.
//! 3. `join_all`: iterate, call `.as_ref()` on each item, push into one `String`.
//! 4. `file_stem`: `Path::file_stem` returns `Option<&OsStr>`; `.to_str()` gives `Option<&str>`.
//!
//! **Run:** `cargo test -p m14-exercises ex02`

use std::path::Path;

/// Was: `fn word_count(text: &String) -> usize`.
///
/// Count whitespace-separated words.
pub fn word_count(text: impl AsRef<str>) -> usize {
    // Inner-function trick: the generic shell is tiny and gets monomorphized per caller type;
    // the real body is compiled exactly once. std uses this pattern (e.g. `fs::read`).
    fn inner(text: &str) -> usize {
        text.split_whitespace().count()
    }
    inner(text.as_ref())
}

/// Was: `fn sum(values: &Vec<i64>) -> i64`. clippy::ptr_arg flags `&Vec<T>` parameters.
pub fn sum(values: &[i64]) -> i64 {
    values.iter().sum()
}

/// Was: `fn shout(s: &String) -> String`. Returns `s` upper-cased with a trailing `!`.
pub fn shout(s: &str) -> String {
    // Pre-size: one allocation instead of growing twice.
    let mut out = String::with_capacity(s.len() + 1);
    out.push_str(&s.to_uppercase());
    out.push('!');
    out
}

/// Was: `fn join_all(parts: &Vec<String>, sep: &String) -> String`.
///
/// Join any sequence of string-likes with `sep`. Works for `["a", "b"]`, `vec![String]`,
/// `&[&str]`, an iterator of `String`s, etc.
pub fn join_all<I, S>(parts: I, sep: &str) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = String::new();
    for (i, part) in parts.into_iter().enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        out.push_str(part.as_ref());
    }
    out
}

/// Was: `fn file_stem(path: &String) -> Option<String>`.
///
/// The file name without its extension, if it is valid UTF-8. `"/tmp/report.tar.gz"` -> `"report.tar"`.
pub fn file_stem(path: impl AsRef<Path>) -> Option<String> {
    path.as_ref().file_stem()?.to_str().map(str::to_owned)
}

/// Was: `struct Greeter { name: String }` with `fn new(name: &str) -> Greeter` (always copies).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Greeter {
    name: String,
}

impl Greeter {
    /// `impl Into<String>`: a caller with a `String` moves it in (zero copies); a caller with a
    /// `&str` pays exactly one allocation, which we'd have paid anyway.
    pub fn new(name: impl Into<String>) -> Self {
        Greeter { name: name.into() }
    }

    /// Return a borrow, not `&String` (clippy would not flag a return, but `&str` hides the
    /// representation and lets you change it later).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// We only *read* `other`, so `AsRef<str>` (no ownership needed).
    pub fn greet(&self, other: impl AsRef<str>) -> String {
        format!("{} says hi to {}", self.name, other.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn word_count_accepts_many_string_types() {
        let owned = String::from("a b  c");
        assert_eq!(word_count("hello world"), 2);
        assert_eq!(word_count(&owned), 3);
        assert_eq!(word_count(owned), 3);
        assert_eq!(word_count(""), 0);
        assert_eq!(word_count("  \t\n "), 0);
    }

    #[test]
    fn sum_accepts_vec_array_and_slice() {
        let v = vec![1, 2, 3];
        assert_eq!(sum(&v), 6);
        assert_eq!(sum(&[10, -10]), 0);
        assert_eq!(sum(&v[1..]), 5);
        assert_eq!(sum(&[]), 0);
    }

    #[test]
    fn shout_works() {
        let s = String::from("hey");
        assert_eq!(shout(&s), "HEY!");
        assert_eq!(shout("straße"), "STRASSE!");
        assert_eq!(shout(""), "!");
    }

    #[test]
    fn join_all_accepts_everything() {
        assert_eq!(join_all(["a", "b", "c"], ", "), "a, b, c");
        assert_eq!(
            join_all(vec![String::from("x"), String::from("y")], "-"),
            "x-y"
        );
        let v = [String::from("p"), String::from("q")];
        assert_eq!(join_all(&v, "/"), "p/q");
        assert_eq!(join_all((1..=3).map(|n| n.to_string()), "+"), "1+2+3");
        assert_eq!(join_all(Vec::<&str>::new(), ","), "");
        assert_eq!(join_all(["solo"], ","), "solo");
    }

    #[test]
    fn file_stem_accepts_str_string_path_pathbuf() {
        assert_eq!(
            file_stem("/tmp/report.tar.gz").as_deref(),
            Some("report.tar")
        );
        assert_eq!(
            file_stem(String::from("notes.txt")).as_deref(),
            Some("notes")
        );
        assert_eq!(
            file_stem(Path::new("dir/Makefile")).as_deref(),
            Some("Makefile")
        );
        assert_eq!(file_stem(PathBuf::from("/")), None);
        assert_eq!(file_stem(""), None);
    }

    #[test]
    fn greeter_into_string_and_as_ref() {
        let g = Greeter::new("Ann");
        let name = String::from("Bob");
        let g2 = Greeter::new(name); // moved in, no copy
        assert_eq!(g.name(), "Ann");
        assert_eq!(g.greet("Bob"), "Ann says hi to Bob");
        assert_eq!(g.greet(String::from("Cy")), "Ann says hi to Cy");
        assert_eq!(g2.greet(g.name()), "Bob says hi to Ann");
    }
}
