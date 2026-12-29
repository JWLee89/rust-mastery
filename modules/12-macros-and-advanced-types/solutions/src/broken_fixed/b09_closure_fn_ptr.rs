//! b09 — E0308: closures can only be coerced to `fn` types if they do not capture any variables.
//!
//! **Why it fails:** a `fn(i32) -> i32` is a bare code address (8 bytes). A closure that captures
//! `offset` is a struct holding that `offset`; its code needs the struct as a hidden first
//! argument, so it cannot be squeezed into a bare code address. Non-capturing closures have
//! no state and *can* coerce.
//!
//! **Fix (shown):** store boxed trait objects, which carry a data pointer *and* a vtable. The
//! alternative fix keeps `fn` pointers but changes the signature to `fn(i32, i32) -> i32` and
//! passes `offset` explicitly at call time (no allocation, no captures).

pub fn table(offset: i32) -> Vec<Box<dyn Fn(i32) -> i32>> {
    vec![Box::new(|x| x * 2), Box::new(move |x| x + offset)]
}

#[cfg(test)]
mod tests {
    #[test]
    fn table_works() {
        let t = super::table(10);
        assert_eq!(t[0](4), 8);
        assert_eq!(t[1](4), 14);
    }
}
