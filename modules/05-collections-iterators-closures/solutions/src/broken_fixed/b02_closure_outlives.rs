//! b02 — E0373: closure may outlive the current function, but it borrows a local.
//!
//! **Why it fails:** closures capture by the *least* powerful mode that works. `x + n` only
//! reads `n`, so the closure captures `&n`. But `n` is a local that dies when `make_adder`
//! returns, and the closure is returned — it would hold a dangling reference.
//!
//! **Fix:** `move` makes the closure capture `n` (and `name`) *by value*, so it owns its data.
//! For `i32` that is a copy; for `String` it is a move of the 24-byte header (no heap copy).

pub fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    move |x| x + n
}

pub fn make_greeter(name: String) -> Box<dyn Fn() -> String> {
    Box::new(move || format!("hello, {name}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn closures_work_after_return() {
        assert_eq!(super::make_adder(2)(3), 5);
        assert_eq!(super::make_greeter("rust".into())(), "hello, rust");
    }
}
