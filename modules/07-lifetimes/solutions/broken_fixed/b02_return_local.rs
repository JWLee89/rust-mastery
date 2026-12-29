//! b02 fixed. `upper` is owned by the function's stack frame and freed on return; no lifetime
//! annotation can change that. Return the owned `String` (moving it out costs 24 bytes of copy,
//! not a heap copy).
//!
//! Alternative: `Cow<'_, str>` if you often don't need to allocate (e.g. already uppercase).

pub fn shout(s: &str) -> String {
    s.to_uppercase()
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::shout("hey"), "HEY");
    }
}
