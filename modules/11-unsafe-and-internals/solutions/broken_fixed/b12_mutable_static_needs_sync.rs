//! b12 fixed. Every thread can reach a `static`, so its type must be `Sync` (E0277).
//! `RefCell`'s borrow counter isn't atomic; `Mutex` is the thread-safe equivalent and has a
//! `const fn new`.

use std::sync::Mutex;

static REGISTRY: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn register(name: &str) -> usize {
    let mut r = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    r.push(name.to_owned());
    r.len()
}
// Single-threaded alternative: `thread_local! { static REGISTRY: RefCell<Vec<String>> = ... }`
// (one registry per thread; access with `REGISTRY.with_borrow_mut(|r| ...)`).

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert!(super::register("a") >= 1);
    }
}
