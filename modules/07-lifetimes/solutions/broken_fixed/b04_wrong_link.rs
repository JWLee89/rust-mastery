//! b04 fixed. The body returns a slice of `haystack` (or a `'static` literal, which coerces to
//! any shorter lifetime), so the output must be tied to `haystack`'s lifetime. `needle` is only
//! read during the call and gets its own (elided) lifetime. With the old signature the caller
//! could not drop `needle` (a local) while keeping the result.

pub fn find_after<'a>(haystack: &'a str, needle: &str) -> &'a str {
    match haystack.find(needle) {
        Some(i) => &haystack[i + needle.len()..],
        None => "",
    }
}

pub fn caller(text: &str) -> &str {
    let needle = String::from("=");
    find_after(text, &needle)
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::caller("k=v"), "v");
        assert_eq!(super::caller("kv"), "");
    }
}
