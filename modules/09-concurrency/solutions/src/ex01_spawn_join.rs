//! # ex01 — spawn, move, join (solution)
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Concepts:** `thread::spawn`, `move` closures, `JoinHandle<T>`, `join()` returning
//! `Result<T, Box<dyn Any + Send>>`, `thread::Builder` names, panic payloads.
//!
//! **Run:** `cargo test -p m09-solutions ex01`

use std::thread;

/// Spawns one thread per `i in 0..n`; thread `i` returns `i * i`. Results come back in
/// order of `i`, no matter which thread finished first.
pub fn spawn_squares(n: u64) -> Vec<u64> {
    // Phase 1: spawn everything. Collecting the handles into a Vec FIRST matters: if we
    // wrote `.map(spawn).map(join)` lazily, each thread would be joined before the next
    // one is spawned and we would run them one at a time.
    let handles: Vec<_> = (0..n).map(|i| thread::spawn(move || i * i)).collect();
    // Phase 2: join in spawn order. `join` blocks until that thread finishes.
    handles
        .into_iter()
        .map(|h| h.join().expect("square thread panicked"))
        .collect()
}

/// Spawns one named thread per entry in `names`. Each thread returns the name it sees
/// via `thread::current().name()`. Returns the names in input order.
pub fn spawn_named(names: &[&str]) -> Vec<String> {
    let handles: Vec<_> = names
        .iter()
        .map(|&name| {
            thread::Builder::new()
                // Builder::name takes a String: the thread owns its name.
                .name(name.to_string())
                // The closure borrows nothing from `names`, so it is 'static.
                .spawn(|| thread::current().name().unwrap_or("<unnamed>").to_string())
                // Builder::spawn returns io::Result: the OS can refuse to create a thread.
                .expect("failed to spawn thread")
        })
        .collect();
    handles.into_iter().map(|h| h.join().unwrap()).collect()
}

/// Moves `v` into a new thread, which returns `(len, sum)`.
pub fn move_into_thread(v: Vec<i32>) -> (usize, i32) {
    // `move` transfers ownership of `v` into the closure (and thus the thread). The heap
    // buffer is not copied: only the 24-byte (ptr, cap, len) header moves.
    thread::spawn(move || (v.len(), v.iter().sum()))
        .join()
        .unwrap()
}

/// Runs `f` on a new thread. Returns `Ok(value)` if it returned normally, or
/// `Err(message)` with the panic message if it panicked. Messages from `panic!("literal")`
/// are `&'static str`; formatted messages (`panic!("{x}")`) are `String`. Anything else
/// becomes `"<non-string panic>"`.
pub fn run_catching(f: fn() -> i32) -> Result<i32, String> {
    // A panic unwinds only the panicking thread; `join` reports it as Err(payload).
    thread::spawn(f).join().map_err(|payload| {
        // payload: Box<dyn Any + Send>. Try the two common concrete types.
        if let Some(s) = payload.downcast_ref::<&'static str>() {
            (*s).to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "<non-string panic>".to_string()
        }
    })
}

// Alternative approaches:
// - For borrowing instead of moving, use `thread::scope` (ex02): no `move`, no 'static.
// - `std::panic::catch_unwind` catches a panic on the *same* thread; `join` is the
//   cross-thread version of the same idea.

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
