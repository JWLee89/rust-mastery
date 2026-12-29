//! # ex01 — spawn, move, join
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Concepts:** `thread::spawn`, `move` closures, `JoinHandle<T>`, `join()` returning
//! `Result<T, Box<dyn Any + Send>>`, `thread::Builder` names, panic payloads.
//!
//! **Hints (read one at a time, only when stuck):**
//! 1. Spawn ALL threads first (collect the `JoinHandle`s into a `Vec`), then join them; a lazy `map(spawn).map(join)` chain runs the threads one at a time.
//! 2. `thread::Builder::new().name(..).spawn(..)` returns `io::Result<JoinHandle<T>>`.
//! 3. `join()` returns `Err(Box<dyn Any + Send>)` on panic; try `downcast_ref::<&'static str>()` and then `downcast_ref::<String>()`.
//!
//! **Run:** `cargo test -p m09-exercises ex01`

use std::thread;

/// Spawns one thread per `i in 0..n`; thread `i` returns `i * i`. Results come back in
/// order of `i`, no matter which thread finished first.
pub fn spawn_squares(n: u64) -> Vec<u64> {
    todo!()
}

/// Spawns one named thread per entry in `names`. Each thread returns the name it sees
/// via `thread::current().name()`. Returns the names in input order.
pub fn spawn_named(names: &[&str]) -> Vec<String> {
    todo!()
}

/// Moves `v` into a new thread, which returns `(len, sum)`.
pub fn move_into_thread(v: Vec<i32>) -> (usize, i32) {
    todo!()
}

/// Runs `f` on a new thread. Returns `Ok(value)` if it returned normally, or
/// `Err(message)` with the panic message if it panicked. Messages from `panic!("literal")`
/// are `&'static str`; formatted messages (`panic!("{x}")`) are `String`. Anything else
/// becomes `"<non-string panic>"`.
pub fn run_catching(f: fn() -> i32) -> Result<i32, String> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_in_order() {
        assert_eq!(spawn_squares(6), vec![0, 1, 4, 9, 16, 25]);
    }

    #[test]
    fn squares_zero_threads() {
        assert!(spawn_squares(0).is_empty());
    }

    #[test]
    fn named_threads_report_their_names() {
        let names = ["alpha", "beta", "gamma"];
        assert_eq!(spawn_named(&names), vec!["alpha", "beta", "gamma"]);
    }

    #[test]
    fn named_threads_empty() {
        assert!(spawn_named(&[]).is_empty());
    }

    #[test]
    fn move_vec_into_thread() {
        assert_eq!(move_into_thread(vec![1, 2, 3, 4]), (4, 10));
        assert_eq!(move_into_thread(vec![]), (0, 0));
    }

    #[test]
    fn catching_ok() {
        assert_eq!(run_catching(|| 42), Ok(42));
    }

    #[test]
    fn catching_static_str_panic() {
        assert_eq!(run_catching(|| panic!("boom")), Err("boom".to_string()));
    }

    #[test]
    fn catching_formatted_panic() {
        fn f() -> i32 {
            let n = 7;
            panic!("bad value {n}")
        }
        assert_eq!(run_catching(f), Err("bad value 7".to_string()));
    }

    #[test]
    fn catching_non_string_panic() {
        fn f() -> i32 {
            std::panic::panic_any(123_u8)
        }
        assert_eq!(run_catching(f), Err("<non-string panic>".to_string()));
    }
}
