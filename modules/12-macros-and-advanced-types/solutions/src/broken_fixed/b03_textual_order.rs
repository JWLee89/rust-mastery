//! b03 — "cannot find macro `double` in this scope".
//!
//! **Why it fails:** `macro_rules!` macros have *textual* scope (like `let` bindings, not like
//! items): a macro is visible only after its definition, in source order, including in child
//! modules that come after it. Functions can be used before they are defined; `macro_rules!`
//! macros cannot.
//!
//! **Fix:** move the definition above its first use. Alternatives: `#[macro_export]` (puts it at
//! the crate root with path-based scope, usable as `crate::double!`) or, since Rust 2018,
//! `pub(crate) use double;` after the definition to give it a path you can import elsewhere.

macro_rules! double {
    ($e:expr) => {
        2 * $e
    };
}

pub fn eight() -> i32 {
    double!(4)
}

#[cfg(test)]
mod tests {
    #[test]
    fn doubles() {
        assert_eq!(super::eight(), 8);
    }
}
