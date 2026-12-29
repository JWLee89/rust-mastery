//! # ex11 — Dynamically sized types and `?Sized`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** work with DSTs (`str`, `[T]`, `dyn Trait`, and structs whose *last* field is a DST):
//!
//! * `show<T: ?Sized + Debug>(t: &T)` formats anything Debug, **including** `str`, `[i32]` and
//!   `dyn Debug` (a plain `T: Debug` implicitly means `T: Sized + Debug`, which rejects them).
//! * `Tagged<T: ?Sized> { tag: u32, data: T }`: a custom DST when `T = [u8]`.
//!   * `unsize` coerces `&Tagged<[u8; 4]>` into `&Tagged<[u8]>` (an *unsizing coercion*: the
//!     compiler attaches the length 4 as pointer metadata).
//!   * `checksum(&Tagged<[u8]>)` returns `tag + sum of bytes` (as `u32`) and works for any length.
//! * `boxed_str` / `shared_str`: turn a `&str` into an owned `Box<str>` / `Rc<str>` (one
//!   allocation, no capacity field: the right type for immutable strings).
//! * `predict_pointer_sizes()`: predict the size of 6 pointer types on a 64-bit target.
//! * `debug_all(&[&dyn Debug]) -> Vec<String>`: heterogeneous list via trait objects.
//!
//! **Concepts:** `Sized` as an implicit bound, `?Sized` ("maybe sized") relaxes it, fat pointers
//! (data pointer + metadata: a length for slices/str, a vtable pointer for `dyn`), DST structs,
//! unsizing coercions (`CoerceUnsized`), `Box<str>`/`Rc<str>`/`Arc<[T]>`.
//!
//! **Hints (progressive):**
//! 1. `?Sized` only works behind a pointer: `&T`, `Box<T>`, `Rc<T>`, never by value.
//! 2. `unsize` is a one-liner: return the argument, and the return type triggers the coercion.
//! 3. `Box::from(s)` / `Rc::from(s)` (or `.into()`) copy the bytes into a right-sized allocation.
//! 4. Fat pointers are two words; thin pointers one word.
//!
//! **Run:** `cargo test -p m12-exercises ex11`

use std::fmt::Debug;
use std::rc::Rc;

/// Debug-formats any value, sized or not.
pub fn show<T: ?Sized + Debug>(t: &T) -> String {
    // `T: ?Sized` is fine here because we only ever touch `t` through a reference.
    format!("{t:?}")
}

/// A header followed by data. When `T` is a slice, this struct is itself a DST: its size is only
/// known at runtime (stored in the fat pointer). The DST field must be the *last* field.
#[derive(Debug)]
pub struct Tagged<T: ?Sized> {
    pub tag: u32,
    pub data: T,
}

/// Unsizing coercion: `&Tagged<[u8; 4]>` -> `&Tagged<[u8]>` (pointer gains a length of 4).
pub fn unsize(t: &Tagged<[u8; 4]>) -> &Tagged<[u8]> {
    // No code runs here; the compiler only builds a fat pointer (address, 4).
    t
}

/// `tag + sum(data)` for a `Tagged` of any length.
pub fn checksum(t: &Tagged<[u8]>) -> u32 {
    t.tag + t.data.iter().map(|&b| u32::from(b)).sum::<u32>()
}

/// An owned, immutable string: ptr + len (16 bytes), versus `String`'s ptr + cap + len (24).
pub fn boxed_str(s: &str) -> Box<str> {
    Box::from(s)
}

/// A reference-counted string: one allocation holding the counts and the bytes. Cloning it is a
/// refcount bump, not a copy. Great for many owners of the same immutable text (interning, ASTs).
pub fn shared_str(s: &str) -> Rc<str> {
    Rc::from(s)
}

/// Predict on a 64-bit target: sizes of
/// `[&u8, &[u8], &str, &dyn Debug, Box<str>, &Tagged<[u8]>]`.
pub fn predict_pointer_sizes() -> [usize; 6] {
    // thin: &u8 = 8. Fat (ptr + metadata): &[u8] = ptr+len, &str = ptr+len,
    // &dyn Debug = ptr+vtable, Box<str> = ptr+len, &Tagged<[u8]> = ptr+len (metadata of the
    // last field becomes the metadata of the whole struct).
    [8, 16, 16, 16, 16, 16]
}

/// Debug-formats a heterogeneous list.
pub fn debug_all(items: &[&dyn Debug]) -> Vec<String> {
    // `show` accepts `dyn Debug` thanks to `?Sized`; each call dispatches through the vtable.
    items.iter().map(|item| show(*item)).collect()
}

// Alternative approaches: a DST struct can also be created on the heap via
// `Box<Tagged<[u8; N]>>` -> `Box<Tagged<[u8]>>` (same coercion, owned). Building one with a
// runtime length needs unsafe allocation code (see Module 11), which is why crates like
// `slice-dst` exist.

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn show_sized_and_unsized() {
        assert_eq!(show(&5), "5");
        assert_eq!(show("hi"), "\"hi\""); // T = str
        let v = [1, 2, 3];
        assert_eq!(show(&v[..]), "[1, 2, 3]"); // T = [i32]
        let d: &dyn Debug = &'c';
        assert_eq!(show(d), "'c'"); // T = dyn Debug
    }

    #[test]
    fn tagged_unsizing_and_checksum() {
        let t = Tagged {
            tag: 100,
            data: [1u8, 2, 3, 4],
        };
        let u: &Tagged<[u8]> = unsize(&t);
        assert_eq!(u.data.len(), 4);
        assert_eq!(checksum(u), 110);
        // Direct coercion works for any N, not just 4:
        let big = Tagged {
            tag: 0,
            data: [255u8; 10],
        };
        assert_eq!(checksum(&big), 2550);
        let empty = Tagged { tag: 7, data: [] };
        assert_eq!(checksum(&empty), 7);
    }

    #[test]
    fn tagged_boxed() {
        let b: Box<Tagged<[u8]>> = Box::new(Tagged {
            tag: 1,
            data: [9u8, 9],
        });
        assert_eq!(checksum(&b), 19);
        assert_eq!(size_of::<Box<Tagged<[u8]>>>(), 16);
    }

    #[test]
    fn owned_unsized_strings() {
        let b = boxed_str("ferris");
        assert_eq!(&*b, "ferris");
        assert_eq!(size_of::<Box<str>>(), 16);
        assert_eq!(size_of::<String>(), 24);

        let r1 = shared_str("crab");
        let r2 = Rc::clone(&r1);
        assert_eq!(Rc::strong_count(&r1), 2);
        assert!(
            std::ptr::eq(r1.as_ptr(), r2.as_ptr()),
            "clone must share the bytes"
        );
    }

    #[test]
    fn pointer_size_prediction() {
        let actual = [
            size_of::<&u8>(),
            size_of::<&[u8]>(),
            size_of::<&str>(),
            size_of::<&dyn Debug>(),
            size_of::<Box<str>>(),
            size_of::<&Tagged<[u8]>>(),
        ];
        assert_eq!(predict_pointer_sizes(), actual);
    }

    #[test]
    fn heterogeneous_debug() {
        let out = debug_all(&[&1, &"two", &Some(3.5), &['x']]);
        assert_eq!(out, ["1", "\"two\"", "Some(3.5)", "['x']"]);
        assert!(debug_all(&[]).is_empty());
    }
}
