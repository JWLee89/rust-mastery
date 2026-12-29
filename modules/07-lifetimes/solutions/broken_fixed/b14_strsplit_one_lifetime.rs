//! b14 fixed. With one `'a`, `StrSplit::new(s, &delim)` forces `'a` to be no longer than the
//! local `delim`, and since `Item = &'a str`, the returned item cannot escape the function
//! (E0515). Items only ever point into the haystack, so give the delimiter its own lifetime.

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

impl<'h> Iterator for StrSplit<'h, '_> {
    type Item = &'h str;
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
    StrSplit::new(s, &delim)
        .next()
        .expect("always at least one item")
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::until_char("ab,c", ','), "ab");
    }
}
