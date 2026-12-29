//! b04 fixed. `unsafe fn` declares a contract for callers; the body is safe code like any
//! other, so each unsafe operation goes in its own `unsafe {}` with its own justification.

#![deny(unsafe_op_in_unsafe_fn)]

/// Returns the element at `i` without bounds checking.
///
/// # Safety
/// `i` must be less than `xs.len()`.
pub unsafe fn get_unchecked_i32(xs: &[i32], i: usize) -> i32 {
    // SAFETY: the caller guarantees `i < xs.len()`, so `add(i)` stays in bounds and points
    // at an initialized, aligned i32 borrowed from `xs`.
    unsafe { *xs.as_ptr().add(i) }
    // std equivalent: `unsafe { *xs.get_unchecked(i) }`
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        // SAFETY: 1 < 3.
        assert_eq!(unsafe { super::get_unchecked_i32(&[1, 2, 3], 1) }, 2);
    }
}
