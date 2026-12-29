//! b03 — E0525: expected a closure that implements `Fn`, but it only implements `FnOnce`.
//!
//! **Why it fails:** `let owned = words;` moves the captured Vec *out of the closure's state*.
//! After the first call the state is gone, so the closure can only be called once: the
//! compiler infers `FnOnce` only. `call_twice` needs `Fn`.
//!
//! **Fix A (the closure didn't really need ownership):** borrow inside the body —
//! `words.len()` — so the closure is `Fn`. Shown below.
//!
//! **Fix B (it really must consume):** then calling it twice is a logic error. Change the API to
//! take `FnOnce` and call it once, or clone inside the body (`let owned = words.clone();`) to
//! pay for a fresh copy per call.

pub fn call_twice<F: Fn() -> usize>(f: F) -> usize {
    f() + f()
}

pub fn demo() -> usize {
    let words = [String::from("a"), String::from("bb")];
    let count = move || words.len(); // still `move` (owns the Vec) but only *reads* it -> Fn
    call_twice(count)
}

#[cfg(test)]
mod tests {
    #[test]
    fn called_twice() {
        assert_eq!(super::demo(), 4);
    }
}
