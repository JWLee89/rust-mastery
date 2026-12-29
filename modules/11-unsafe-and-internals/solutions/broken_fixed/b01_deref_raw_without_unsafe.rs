//! b01 fixed. Creating `*const i32` is safe; *dereferencing* it is an unsafe operation (E0133)
//! because the compiler can't know whether it's null, dangling, misaligned or uninit.

pub fn first_or_zero(xs: &[i32]) -> i32 {
    if xs.is_empty() {
        return 0;
    }
    let p: *const i32 = xs.as_ptr();
    // SAFETY: `xs` is non-empty, so `as_ptr()` points at element 0: in bounds, aligned,
    // initialized, and kept alive by the `&[i32]` borrow for the whole function.
    unsafe { *p }
    // Better: no unsafe at all. `xs.first().copied().unwrap_or(0)`
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::first_or_zero(&[]), 0);
        assert_eq!(super::first_or_zero(&[7, 8]), 7);
    }
}
