//! b02 fixed. Edition 2024 requires `unsafe extern`: declaring a foreign signature is an
//! unchecked promise (get it wrong and every call is UB), so the keyword marks where that
//! promise is made.

use std::ffi::{CStr, c_char};

unsafe extern "C" {
    fn strlen(s: *const c_char) -> usize;
}

/// Safe because `&CStr` guarantees a live, NUL-terminated buffer: strlen's only precondition.
pub fn c_strlen(s: &CStr) -> usize {
    // SAFETY: see above; the pointer is valid for the duration of the call.
    unsafe { strlen(s.as_ptr()) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::c_strlen(c"four"), 4);
    }
}
