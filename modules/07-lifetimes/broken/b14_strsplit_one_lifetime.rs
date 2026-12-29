//! b14 — one lifetime where two are needed (E0515)
//!
//! `StrSplit` uses ONE lifetime for both the haystack and the delimiter. That forces the
//! results to live only as long as the (local) delimiter. Fix the type so `until_char` compiles.
//! Run:  rustc --edition 2024 --crate-type lib broken/b14_strsplit_one_lifetime.rs
//!
//! Hint 1: The yielded items only ever point into `remainder` (the haystack).
//! Hint 2: Give the delimiter its own lifetime parameter: `StrSplit<'h, 'd>`.

pub struct StrSplit<'a> {
    remainder: Option<&'a str>,
    delimiter: &'a str,
}

impl<'a> StrSplit<'a> {
    pub fn new(haystack: &'a str, delimiter: &'a str) -> Self {
        StrSplit { remainder: Some(haystack), delimiter }
    }
}

impl<'a> Iterator for StrSplit<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<Self::Item> {
        let rem = self.remainder.as_mut()?;
        if let Some(i) = rem.find(self.delimiter) {
            let item = &rem[..i];
            *rem = &rem[i + self.delimiter.len()..];
            Some(item)
        } else {
            self.remainder.take()
        }
    }
}

pub fn until_char(s: &str, c: char) -> &str {
    let delim = format!("{c}");
    StrSplit::new(s, &delim).next().expect("always at least one item")
}
