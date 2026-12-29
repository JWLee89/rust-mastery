//! b07 fixed. `normalized` is owned by the function's stack frame and dropped on return;
//! the returned `&str`s would dangle (E0515). Lifetime annotations cannot extend a value's
//! life. Two honest fixes:
//!
//! 1. Return owned tokens (`Vec<String>`): simple, one allocation per token.
//! 2. Make the caller own the normalized text and return slices tied to it (zero-copy).
//!    This is how fast lexers work: the source outlives the tokens.

pub fn tokenize_owned(src: &str) -> Vec<String> {
    src.to_lowercase().split_whitespace().map(str::to_owned).collect()
}

/// Zero-copy: `normalized` must already be lower-cased by the caller.
pub fn tokenize_borrowed(normalized: &str) -> Vec<&str> {
    normalized.split_whitespace().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_versions() {
        assert_eq!(tokenize_owned("Hello  World"), vec!["hello", "world"]);
        let owned = "Hello  World".to_lowercase();
        assert_eq!(tokenize_borrowed(&owned), vec!["hello", "world"]);
    }
}
