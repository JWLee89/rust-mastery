//! b11 fixed.
//!
//! What would go wrong if the original compiled: `target: &'static str` promises "this always
//! points at data that lives forever". `overwrite(&mut target, &local)` would store a pointer to
//! `local`'s heap buffer into it. `local` is freed at the end of the block, and `println!`
//! would then read freed memory (use-after-free).
//!
//! Why the compiler catches it: `&mut T` is INVARIANT in `T`. `T` here is `&'static str`, so
//! `'a` in `overwrite` must be exactly `'static`, which forces `&local` to be `&'static str`, so
//! "`local` does not live long enough" (E0597). If `&mut T` were covariant, `&mut &'static str`
//! could shrink to `&mut &'short str` and the bad write would type-check.
//!
//! Fix: let `target` have a shorter lifetime (the compiler infers one that fits), and keep the
//! use inside the region where `local` is alive.

pub fn overwrite<'a>(target: &mut &'a str, src: &'a str) {
    *target = src;
}

pub fn main_like() -> String {
    let local = String::from("short-lived");
    let mut target: &str = "static"; // inferred lifetime, not 'static
    overwrite(&mut target, &local);
    target.to_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::main_like(), "short-lived");
    }
}
