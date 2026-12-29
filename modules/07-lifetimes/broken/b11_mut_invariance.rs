//! b11 — `&mut T` is invariant in T (E0597)
//!
//! Read carefully: this compiler error PREVENTS a use-after-free. Explain (in a comment) what
//! would go wrong if it compiled, then change `main_like` so it is sound and compiles.
//! Run:  rustc --edition 2024 --crate-type lib broken/b11_mut_invariance.rs
//!
//! Hint 1: `overwrite` wants `&mut &'a str` where both `'a`s are the same. Here `'a` would have to be 'static.
//! Hint 2: Make `target` a `&str` with a shorter lifetime instead of `&'static str`.

pub fn overwrite<'a>(target: &mut &'a str, src: &'a str) {
    *target = src;
}

pub fn main_like() {
    let mut target: &'static str = "static";
    {
        let local = String::from("short-lived");
        overwrite(&mut target, &local);
    }
    println!("{target}");
}
