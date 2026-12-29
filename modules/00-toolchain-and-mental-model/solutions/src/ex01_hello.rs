//! Solution: ex01 — Hello, functions & strings.
//!
//! Alternative approaches: `greet` could take `impl AsRef<str>` to accept both
//! `String` and `&str`, but plain `&str` is the idiomatic default — callers with a
//! `String` just write `&name` (deref coercion turns `&String` into `&str`).

/// Returns the classic greeting.
///
/// Returning `&'static str` costs nothing: the bytes live in the binary's
/// read-only data section and we just hand out a (pointer, length) pair.
pub fn hello() -> &'static str {
    "Hello, world!"
}

/// Greets `name`, or "stranger" when the name is empty/whitespace.
///
/// We must return an owned `String` because the result is built at runtime.
pub fn greet(name: &str) -> String {
    // `trim()` returns a sub-slice — no allocation.
    let name = name.trim();
    if name.is_empty() {
        // clippy::len_zero would flag `name.len() == 0`; `is_empty` states intent.
        "Hello, stranger!".to_string()
    } else {
        // Inline format args (`{name}`) are the modern style
        // (clippy::uninlined_format_args, pedantic).
        format!("Hello, {name}!")
    }
}

/// Greets everyone in order.
pub fn greet_all(names: &[&str]) -> Vec<String> {
    // Iterator + collect: allocates the Vec once with the right capacity
    // (the iterator reports an exact size_hint). A manual loop with push works too.
    names.iter().map(|n| greet(n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_is_exact() {
        assert_eq!(hello(), "Hello, world!");
    }

    #[test]
    fn greet_uses_name() {
        assert_eq!(greet("Ada"), "Hello, Ada!");
    }

    #[test]
    fn greet_trims_whitespace() {
        assert_eq!(greet("  Grace \n"), "Hello, Grace!");
    }

    #[test]
    fn greet_empty_is_stranger() {
        assert_eq!(greet(""), "Hello, stranger!");
        assert_eq!(greet("   "), "Hello, stranger!");
    }

    #[test]
    fn greet_unicode_name() {
        assert_eq!(greet("Zoë"), "Hello, Zoë!");
    }

    #[test]
    fn greet_accepts_string_via_deref() {
        let owned = String::from("Linus");
        assert_eq!(greet(&owned), "Hello, Linus!");
    }

    #[test]
    fn greet_all_preserves_order() {
        assert_eq!(
            greet_all(&["a", "", "b"]),
            vec!["Hello, a!", "Hello, stranger!", "Hello, b!"]
        );
    }

    #[test]
    fn greet_all_empty() {
        assert!(greet_all(&[]).is_empty());
    }
}
