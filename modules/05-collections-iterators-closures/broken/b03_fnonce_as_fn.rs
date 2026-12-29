// Make it compile: `call_twice` must call the closure two times.
// Run: rustc --edition 2024 --crate-type lib broken/b03_fnonce_as_fn.rs
// Expected error: E0525 (expected a closure that implements the `Fn` trait,
// but this closure only implements `FnOnce`)
// There are at least two valid fixes. Which one is right depends on what the caller *means*.

pub fn call_twice<F: Fn() -> usize>(f: F) -> usize {
    f() + f()
}

pub fn demo() -> usize {
    let words = vec![String::from("a"), String::from("bb")];
    let consume = move || {
        let owned: Vec<String> = words; // moves `words` OUT of the closure's state
        owned.len()
    };
    call_twice(consume)
}
