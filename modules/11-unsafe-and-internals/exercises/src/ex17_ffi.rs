//! # ex17: FFI basics: calling C, being called by C, strings across the boundary ★★★
//!
//! **Goal:** declare C functions in an edition-2024 `unsafe extern "C"` block, wrap them
//! in safe Rust APIs, pass a Rust callback to C (`qsort`), export Rust functions with a
//! C ABI (`#[unsafe(no_mangle)] extern "C"`), and move strings both ways with
//! `CString`/`CStr` without leaking or double-freeing.
//!
//! **Concepts:** `unsafe extern "C" { ... }` (required in edition 2024), `safe fn` items
//! inside it, `core::ffi::{c_char, c_int, c_void, CStr}`, `std::ffi::CString`,
//! `c"literal"` C-string literals, `Option<extern "C" fn>` as a nullable function
//! pointer, `CString::into_raw`/`from_raw` ownership transfer, why panics must not cross
//! `extern "C"` (they abort since Rust 1.81).
//!
//! **Hints (progressive):**
//! 1. Declare in one block:
//!    `unsafe extern "C" { fn strlen(s: *const c_char) -> usize; fn qsort(...); }`.
//!    The libc that std already links provides them; no build script needed.
//! 2. `c_strlen(s: &CStr)` is safe: a `&CStr` is guaranteed NUL-terminated, which is
//!    `strlen`'s whole precondition.
//! 3. The qsort comparator is `unsafe extern "C" fn(*const c_void, *const c_void) -> c_int`.
//!    Cast the pointers to `*const i32`, read them, return `a.cmp(&b) as c_int`
//!    (`Ordering` is `repr(i8)`: -1, 0, 1).
//! 4. Exported functions that take raw pointers should be `unsafe extern "C" fn` with a
//!    `# Safety` doc (clippy: `not_unsafe_ptr_arg_deref`). Check for null anyway: C
//!    callers love passing NULL.
//! 5. A string you hand to C via `CString::into_raw` must come back to Rust's
//!    `CString::from_raw` to be freed. Never let C `free()` it (different allocators).
//!
//! Run: `cargo test -p m11-exercises ex17`

use std::cmp::Ordering;
use std::ffi::{CStr, CString, NulError, c_char, c_int, c_void};

// Edition 2024: `extern` blocks must be written `unsafe extern`. The `unsafe` is *your*
// promise that these signatures match the real C declarations (the compiler can't check).
unsafe extern "C" {
    /// `size_t strlen(const char *s);`
    fn strlen(s: *const c_char) -> usize;

    /// `void qsort(void *base, size_t nmemb, size_t size,
    ///             int (*compar)(const void *, const void *));`
    fn qsort(
        base: *mut c_void,
        nmemb: usize,
        size: usize,
        compar: Option<unsafe extern "C" fn(*const c_void, *const c_void) -> c_int>,
    );

    /// `int isdigit(int c);` is UB unless `c` fits in an `unsigned char` (or is EOF), so
    /// it can't be declared `safe fn`; our safe wrapper narrows the input to `u8`.
    /// Mark an item `safe fn` only when *every* argument value is fine (e.g.
    /// `safe fn getpid() -> c_int;`). Note `abs(INT_MIN)` is UB too: C is full of these.
    fn isdigit(c: c_int) -> c_int;
}

/// Safe wrapper: the type `&CStr` already guarantees the NUL terminator.
pub fn c_strlen(s: &CStr) -> usize {
    todo!()
}

/// Length of a Rust string as C sees it. Fails if the string has an interior NUL.
pub fn c_strlen_of_str(s: &str) -> Result<usize, NulError> {
    todo!()
}

/// ASCII digit test through C's `isdigit`.
pub fn c_is_digit(b: u8) -> bool {
    todo!()
}

/// The comparator C calls back into. `extern "C"` makes it use the C calling convention.
unsafe extern "C" fn cmp_i32(a: *const c_void, b: *const c_void) -> c_int {
    // TODO: compare the two i32s. Return 0 for now: panicking inside an
    // `extern "C"` fn would abort the whole test binary.
    0
}

/// Sort a slice using C's `qsort` and our Rust comparator.
pub fn qsort_i32(xs: &mut [i32]) {
    todo!()
}

/// Generic version: sort any `T: Ord` with qsort, by monomorphizing the comparator.
pub fn qsort_by_ord<T: Ord>(xs: &mut [T]) {
    todo!()
}

/// Exported with a stable symbol name and the C ABI, callable from C as
/// `int64_t m11_sum_i32(const int32_t *ptr, size_t len);`. Returns 0 for NULL.
///
/// # Safety
/// If `ptr` is non-null it must point to `len` readable, initialized, aligned `i32`s.
// Edition 2024: `no_mangle` is an *unsafe attribute* (two exported symbols with the same
// name are UB at link time), so it's spelled `#[unsafe(no_mangle)]`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn m11_sum_i32(ptr: *const i32, len: usize) -> i64 {
    // TODO (returns a dummy value: never panic across extern "C")
    0
}

/// Returns a freshly allocated C string `"hello, <name>!"`, or NULL if `name` is NULL or
/// not UTF-8. The caller owns it and must release it with [`m11_free_string`].
///
/// # Safety
/// `name` must be NULL or a valid NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn m11_greet(name: *const c_char) -> *mut c_char {
    // TODO (returns a dummy value: never panic across extern "C")
    std::ptr::null_mut()
}

/// Free a string returned by [`m11_greet`]. NULL is a no-op (like C's `free`).
///
/// # Safety
/// `s` must be NULL or a pointer obtained from `m11_greet` that hasn't been freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn m11_free_string(s: *mut c_char) {
    // TODO: take ownership back and free it
}

/// Read a borrowed C string into an owned Rust `String`. `None` for NULL or invalid UTF-8.
///
/// # Safety
/// `p` must be NULL or point to a NUL-terminated string valid for the duration of the call.
pub unsafe fn string_from_c(p: *const c_char) -> Option<String> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strlen_via_cstr_literal() {
        assert_eq!(c_strlen(c"hello"), 5);
        assert_eq!(c_strlen(c""), 0);
        assert_eq!(c_strlen(c"caf\xc3\xa9"), 5, "bytes, not chars");
    }

    #[test]
    fn strlen_of_rust_str() {
        assert_eq!(c_strlen_of_str("rust"), Ok(4));
        assert!(c_strlen_of_str("nul\0inside").is_err());
    }

    #[test]
    #[cfg_attr(miri, ignore)] // Miri can't call arbitrary C functions
    fn isdigit_from_c() {
        assert!(c_is_digit(b'7'));
        assert!(!c_is_digit(b'x'));
        assert!(!c_is_digit(0xFF));
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn qsort_with_rust_callback() {
        let mut v = [5, -1, i32::MAX, 0, i32::MIN, 3, 3];
        qsort_i32(&mut v);
        assert_eq!(v, [i32::MIN, -1, 0, 3, 3, 5, i32::MAX]);
        let mut e: [i32; 0] = [];
        qsort_i32(&mut e);
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn qsort_generic_strings() {
        let mut v = vec![String::from("pear"), "apple".into(), "fig".into()];
        qsort_by_ord(&mut v);
        assert_eq!(v, ["apple", "fig", "pear"]);
        let mut units = [(), ()];
        qsort_by_ord(&mut units);
    }

    #[test]
    fn exported_sum() {
        let xs = [1, 2, 3, i32::MAX];
        // SAFETY: valid pointer and length.
        assert_eq!(unsafe { m11_sum_i32(xs.as_ptr(), xs.len()) }, 6 + i64::from(i32::MAX));
        // SAFETY: NULL is explicitly allowed.
        assert_eq!(unsafe { m11_sum_i32(std::ptr::null(), 10) }, 0);
    }

    #[test]
    fn greet_roundtrip_and_free() {
        // SAFETY: a valid C string literal; the result is freed below.
        unsafe {
            let s = m11_greet(c"ferris".as_ptr());
            assert!(!s.is_null());
            assert_eq!(string_from_c(s).as_deref(), Some("hello, ferris!"));
            m11_free_string(s);
            assert!(m11_greet(std::ptr::null()).is_null());
            assert!(m11_greet(c"\xff".as_ptr()).is_null(), "invalid UTF-8");
            m11_free_string(std::ptr::null_mut());
        }
    }

    #[test]
    fn string_from_c_cases() {
        // SAFETY: NULL and valid literals.
        unsafe {
            assert_eq!(string_from_c(std::ptr::null()), None);
            assert_eq!(string_from_c(c"ok".as_ptr()).as_deref(), Some("ok"));
            assert_eq!(string_from_c(c"\xc3\x28".as_ptr()), None);
        }
    }
}
