//! b15 fixed. `Iterator::next(&mut self) -> Option<Self::Item>`: `Self::Item` is fixed for the
//! whole type and cannot mention the lifetime of each `&mut self` call. Yielding `&self.buf`
//! would let a caller hold item 1 while `next` clears `buf` for item 2 (`collect()` does exactly
//! that). The trait forbids it; a "lending iterator" (GAT-based, not in std) could express it.

/// Fix 1: yield owned data. One allocation per item (here unavoidable: we transform the text).
pub struct UpperLines<'a> {
    input: &'a str,
}

impl<'a> UpperLines<'a> {
    pub fn new(input: &'a str) -> Self {
        UpperLines { input }
    }
}

impl Iterator for UpperLines<'_> {
    type Item = String;
    fn next(&mut self) -> Option<String> {
        if self.input.is_empty() {
            return None;
        }
        let (line, rest) = self.input.split_once('\n').unwrap_or((self.input, ""));
        self.input = rest;
        Some(line.to_uppercase())
    }
}

/// Fix 2: zero-copy, by yielding slices of the INPUT (not of an internal buffer). Works because
/// the items borrow `'a`, which is independent of the `&mut self` borrow.
pub struct Lines<'a> {
    input: &'a str,
}

impl<'a> Iterator for Lines<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        if self.input.is_empty() {
            return None;
        }
        let (line, rest) = self.input.split_once('\n').unwrap_or((self.input, ""));
        self.input = rest;
        Some(line)
    }
}

/// Fix 3: keep the reusable buffer but drop the `Iterator` trait: an inherent method whose
/// result borrows `&mut self` (a hand-rolled lending iterator). Use with `while let`.
pub struct UpperLinesBuf<'a> {
    input: &'a str,
    buf: String,
}

impl<'a> UpperLinesBuf<'a> {
    pub fn new(input: &'a str) -> Self {
        UpperLinesBuf {
            input,
            buf: String::new(),
        }
    }

    pub fn next_line(&mut self) -> Option<&str> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three() {
        assert_eq!(UpperLines::new("a\nb").collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(Lines { input: "a\nb" }.collect::<Vec<_>>(), ["a", "b"]);
        let mut it = UpperLinesBuf::new("x\ny");
        let mut out = Vec::new();
        while let Some(l) = it.next_line() {
            out.push(l.to_owned());
        }
        assert_eq!(out, ["X", "Y"]);
    }
}
