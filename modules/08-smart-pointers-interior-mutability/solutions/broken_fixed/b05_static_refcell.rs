//! b05 fixed. A `static` is shared by all threads, so its type must be `Sync`. `RefCell`'s borrow
//! counter isn't atomic, so `RefCell` is `!Sync`. For write-once data, `OnceLock` is the tool:
//! `Sync`, no locking after initialization, and it hands out `&'static T`.
//!
//! Alternatives: `Mutex<Option<String>>` / `RwLock` if the value really changes later (module 09);
//! `thread_local!` with a `RefCell` if each thread should have its own copy.

use std::sync::OnceLock;

static GREETING: OnceLock<String> = OnceLock::new();

/// Returns `false` if the greeting was already set.
pub fn set_greeting(s: &str) -> bool {
    GREETING.set(s.to_string()).is_ok()
}

pub fn greeting() -> &'static str {
    GREETING.get().map_or("hello", String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works() {
        assert!(set_greeting("hi"));
        assert!(!set_greeting("again"));
        assert_eq!(greeting(), "hi");
    }
}
