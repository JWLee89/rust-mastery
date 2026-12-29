//! # ex01 — Hello, functions & strings  (★ warmup)
//!
//! **Goal:** write your first functions: return a string literal, build a `String`
//! with `format!`, and map over a slice.
//!
//! **Concepts:** `fn`, `&'static str` vs `String`, `format!`, `trim`, `is_empty`,
//! slices `&[T]`, iterator `map` + `collect` (preview of module 05).
//!
//! **Hints (read one at a time):**
//! 1. A string literal like `"hi"` already has type `&'static str`.
//! 2. `format!("Hello, {name}!")` captures the variable `name` directly.
//! 3. `str::trim` removes leading/trailing whitespace; `str::is_empty` checks length 0.
//! 4. `greet_all`: either a `for` loop pushing into `Vec::new()`, or
//!    `names.iter().map(|n| greet(n)).collect()`.
//!
//! **Run:** `cargo test -p m00-exercises ex01`

/// Returns exactly `"Hello, world!"`.
pub fn hello() -> &'static str {
    "Hello, world!"
}

/// Returns `"Hello, <name>!"` with surrounding whitespace removed from `name`.
/// If `name` is empty (after trimming), returns `"Hello, stranger!"`.
pub fn greet(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        String::from("Hello, stranger!")
    } else {
        format!("Hello, {trimmed}!")
    }
}

/// Greets every name, preserving order.
pub fn greet_all(names: &[&str]) -> Vec<String> {
    names.iter().map(|&x| greet(x)).collect()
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
