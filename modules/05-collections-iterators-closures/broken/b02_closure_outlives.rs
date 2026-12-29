// Make it compile: return a closure that adds `n` to its argument.
// Run: rustc --edition 2024 --crate-type lib broken/b02_closure_outlives.rs
// Expected error: E0373 (closure may outlive the current function, but it borrows `n`)

pub fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    |x| x + n
}

pub fn make_greeter(name: String) -> Box<dyn Fn() -> String> {
    Box::new(|| format!("hello, {name}"))
}
