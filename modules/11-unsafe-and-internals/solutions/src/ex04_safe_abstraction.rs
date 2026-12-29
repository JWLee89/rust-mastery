//! # ex04: A safe abstraction with a safety invariant ★★
//!
//! **Goal:** design a type whose *safety invariant* ("every byte is ASCII") lets it
//! skip a check (`from_utf8_unchecked`), and make sure **no safe method can break that
//! invariant**. This is the core skill of unsafe Rust: the `unsafe` block is small,
//! but the proof depends on every line of the module.
//!
//! **Concepts:** validity vs safety invariants, `repr(transparent)` reference casts
//! (`&[u8]` to `&AsciiStr`), privacy as a soundness tool, "unsafe is module-scoped".
//!
//! **Hints (progressive):**
//! 1. `AsciiStr` is `#[repr(transparent)] struct AsciiStr([u8]);`, a dynamically sized
//!    type. A `&AsciiStr` is a fat pointer, just like `&[u8]`.
//! 2. Cast with `&*(bytes as *const [u8] as *const AsciiStr)`. That is sound *only*
//!    because of `repr(transparent)`; without it the layouts are not guaranteed equal.
//! 3. `make_ascii_uppercase` keeps every byte ASCII, so it can be a safe method.
//!    A safe `as_bytes_mut(&mut self) -> &mut [u8]` could NOT be; why?
//! 4. `bool_from_byte`: a `bool` with value 2 is *immediate UB* (a validity invariant).
//!    Check first, never transmute blindly.
//!
//! Run: `cargo test -p m11-exercises ex04`

use std::fmt;

/// A string slice that is guaranteed to contain only ASCII bytes (0..=127).
///
/// Safety invariant: every byte of `self.0` is `< 128`. All code in this module must
/// keep it true, because `as_str` relies on it for soundness.
#[repr(transparent)]
pub struct AsciiStr([u8]);

impl AsciiStr {
    /// Validate and wrap. O(n) once; every later `as_str` is free.
    pub fn from_bytes(bytes: &[u8]) -> Option<&AsciiStr> {
        if !bytes.is_ascii() {
            return None;
        }
        // SAFETY: `AsciiStr` is repr(transparent) over `[u8]`, so `&[u8]` and `&AsciiStr`
        // have identical layout and metadata (the length). The cast keeps the
        // lifetime and provenance. The invariant holds: we just checked `is_ascii`.
        Some(unsafe { &*(bytes as *const [u8] as *const AsciiStr) })
    }

    /// Mutable version: the caller gets `&mut AsciiStr`, which only exposes
    /// invariant-preserving mutations.
    pub fn from_bytes_mut(bytes: &mut [u8]) -> Option<&mut AsciiStr> {
        if !bytes.is_ascii() {
            return None;
        }
        // SAFETY: same layout argument as above; uniqueness carries over from `&mut`.
        Some(unsafe { &mut *(bytes as *mut [u8] as *mut AsciiStr) })
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0 // shared view: callers can't write through it, so the invariant is safe
    }

    /// Zero-cost conversion to `&str`.
    pub fn as_str(&self) -> &str {
        // SAFETY: ASCII is a subset of UTF-8, and the type invariant guarantees every
        // byte is ASCII, so the bytes are valid UTF-8.
        unsafe { std::str::from_utf8_unchecked(&self.0) }
    }

    /// Uppercase in place. ASCII in, ASCII out, so the invariant is preserved.
    pub fn make_ascii_uppercase(&mut self) {
        self.0.make_ascii_uppercase();
    }

    /// Split at `mid`, returning two `AsciiStr`s. Any split of ASCII is ASCII (there are
    /// no multi-byte characters to cut in half), so this never fails except on bounds.
    pub fn split_at(&self, mid: usize) -> Option<(&AsciiStr, &AsciiStr)> {
        let (a, b) = self.0.split_at_checked(mid)?;
        // Re-validating is O(n) but needs no unsafe. Hot code would cast directly with a
        // SAFETY comment ("sub-slices of ASCII are ASCII").
        Some((AsciiStr::from_bytes(a)?, AsciiStr::from_bytes(b)?))
    }

    // NOT provided, on purpose:
    // pub fn as_bytes_mut(&mut self) -> &mut [u8]
    // Safe code could then write 0xFF into it and `as_str` would hand out invalid UTF-8:
    // UB reachable from safe code means the *module* is unsound, even though the bad
    // write happens outside any `unsafe` block. std's `str::as_bytes_mut` is `unsafe fn`
    // for exactly this reason.
}

impl fmt::Display for AsciiStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Convert a byte to `bool` *only* if it's a valid bool (0 or 1).
pub fn bool_from_byte(b: u8) -> Option<bool> {
    match b {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
    // An `unsafe { std::mem::transmute::<u8, bool>(b) }` after the check would also be
    // sound, but it's not faster. The match compiles to a compare and a move.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_ascii_rejects_non_ascii() {
        assert!(AsciiStr::from_bytes(b"hello, world!").is_some());
        assert!(AsciiStr::from_bytes(b"").is_some());
        assert!(AsciiStr::from_bytes("héllo".as_bytes()).is_none());
        assert!(AsciiStr::from_bytes(&[0x7F]).is_some());
        assert!(AsciiStr::from_bytes(&[0x80]).is_none());
    }

    #[test]
    fn as_str_and_len() {
        let s = AsciiStr::from_bytes(b"rust").unwrap();
        assert_eq!(s.as_str(), "rust");
        assert_eq!(s.len(), 4);
        assert!(!s.is_empty());
        assert_eq!(s.as_bytes(), b"rust");
        assert_eq!(s.to_string(), "rust");
    }

    #[test]
    fn zero_copy() {
        let bytes = b"abc".to_vec();
        let s = AsciiStr::from_bytes(&bytes).unwrap();
        assert_eq!(s.as_str().as_ptr(), bytes.as_ptr());
        assert_eq!(std::mem::size_of_val(s), 3);
    }

    #[test]
    fn uppercase_in_place() {
        let mut buf = *b"Hello 42!";
        let s = AsciiStr::from_bytes_mut(&mut buf).unwrap();
        s.make_ascii_uppercase();
        assert_eq!(s.as_str(), "HELLO 42!");
        assert_eq!(&buf, b"HELLO 42!");
        assert!(AsciiStr::from_bytes_mut(&mut [0xC3, 0xA9]).is_none());
    }

    #[test]
    fn split() {
        let s = AsciiStr::from_bytes(b"keyvalue").unwrap();
        let (k, v) = s.split_at(3).unwrap();
        assert_eq!((k.as_str(), v.as_str()), ("key", "value"));
        assert!(s.split_at(9).is_none());
        let (a, b) = s.split_at(8).unwrap();
        assert_eq!((a.len(), b.len()), (8, 0));
    }

    #[test]
    fn bools() {
        assert_eq!(bool_from_byte(0), Some(false));
        assert_eq!(bool_from_byte(1), Some(true));
        assert_eq!(bool_from_byte(2), None);
        assert_eq!(bool_from_byte(255), None);
    }
}
