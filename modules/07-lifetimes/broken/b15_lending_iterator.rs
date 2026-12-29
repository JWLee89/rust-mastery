//! b15 — an Iterator cannot yield references into ITSELF ("lifetime may not live long enough")
//!
//! `Lines` reuses an internal buffer and tries to yield `&str` borrowed from it. The `Iterator`
//! trait cannot express this ("lending/streaming iterator"): items must be valid while `next` is
//! called again. Fix it by yielding OWNED data, or by restructuring to borrow from the input.
//! Run:  rustc --edition 2024 --crate-type lib broken/b15_lending_iterator.rs
//!
//! Hint 1: `fn next(&mut self) -> Option<Self::Item>` — `Self::Item` cannot mention the `&mut self` lifetime.
//! Hint 2: Easiest: `type Item = String`. Zero-copy: store `&'a str` input, yield slices of it.

pub struct Lines<'a> {
    input: &'a str,
    buf: String,
}

impl<'a> Iterator for Lines<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<Self::Item> {
        if self.input.is_empty() {
            return None;
        }
        let (line, rest) = self.input.split_once('\n').unwrap_or((self.input, ""));
        self.input = rest;
        self.buf.clear();
        self.buf.push_str(&line.to_uppercase());
        Some(&self.buf)
    }
}
