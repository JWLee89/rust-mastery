//! b01 fixed. Two reference inputs and no `self`: no elision rule assigns the output lifetime,
//! so we must say which input(s) the result borrows from. A struct field holding a reference
//! always needs a declared lifetime parameter (elision never applies inside struct definitions).

pub fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() { a } else { b }
}

pub struct Highlight<'a> {
    pub text: &'a str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works() {
        assert_eq!(longest("abc", "de"), "abc");
        let s = String::from("hi");
        let h = Highlight { text: &s };
        assert_eq!(h.text, "hi");
    }
}
