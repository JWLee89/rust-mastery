//! # ex02: Raw pointer fundamentals ★
//!
//! **Goal:** get comfortable creating, offsetting, reading and writing raw pointers,
//! and wrapping each use in a *safe* function whose signature makes misuse impossible.
//!
//! **Concepts:** `*const T` / `*mut T`, `as_ptr`/`as_mut_ptr`, `add`, `ptr::swap`,
//! `read_unaligned`, strict provenance (`addr`, `map_addr`), pointer tagging,
//! `// SAFETY:` comments.
//!
//! **Hints (progressive):**
//! 1. `slice.as_ptr()` gives a pointer to element 0; `p.add(i)` moves `i` *elements*
//!    (not bytes) forward. Staying in bounds (or one past the end) is your job.
//! 2. `ptr::swap(a, b)` is fine even if `a == b`; `mem::swap(&mut *a, &mut *b)` is not
//!    (two `&mut` to the same place is UB).
//! 3. A `&[u8]` has alignment 1, so reading a `u32` out of it at an arbitrary offset
//!    needs `read_unaligned`.
//! 4. `p.addr()` gives the address as a `usize` *without* turning the integer back
//!    into a pointer. `p.map_addr(|a| a | 1)` changes the address but keeps the
//!    provenance (the permission to access the allocation).
//!
//! Run: `cargo test -p m11-exercises ex02`

use std::mem::size_of;
use std::ptr;

/// Sum the slice by walking a raw pointer from the start to the end.
/// (Yes, `xs.iter().sum()` is the idiomatic version; this is a pointer exercise.)
pub fn sum_via_ptr(xs: &[i64]) -> i64 {
    let mut total = 0;
    let mut p = xs.as_ptr();
    // `wrapping_add` is not needed: `add` to one-past-the-end is explicitly allowed.
    // SAFETY: `xs.len()` elements starting at `as_ptr()` are one allocation, so the
    // one-past-the-end pointer is in bounds for `add`.
    let end = unsafe { p.add(xs.len()) };
    while p != end {
        // SAFETY: `p` is in `[start, end)`, so it points at a live, initialized,
        // aligned i64 borrowed from `xs`.
        total += unsafe { *p };
        // SAFETY: `p < end`, so `p + 1 <= end` stays in bounds.
        p = unsafe { p.add(1) };
    }
    total
}

/// Reverse a slice in place using two raw pointers walking toward each other.
pub fn reverse_in_place<T>(xs: &mut [T]) {
    let len = xs.len();
    if len < 2 {
        return;
    }
    let base = xs.as_mut_ptr();
    for i in 0..len / 2 {
        // SAFETY: `i < len/2` and `len - 1 - i >= len/2`, so both indices are in bounds
        // and distinct. `ptr::swap` copies through raw pointers and never creates two
        // overlapping `&mut T`, so it would even be sound if they were equal.
        unsafe { ptr::swap(base.add(i), base.add(len - 1 - i)) };
    }
}

/// Read a little-endian `u32` at byte offset `offset` of `buf`, or `None` if it would
/// run past the end. The offset may be odd: the read must not assume alignment.
pub fn u32_le_at(buf: &[u8], offset: usize) -> Option<u32> {
    // `checked_add` so a huge offset cannot overflow and wrap into "in bounds".
    let end = offset.checked_add(size_of::<u32>())?;
    if end > buf.len() {
        return None;
    }
    // SAFETY: bytes `offset..offset+4` are in bounds (checked above) and initialized.
    // `read_unaligned` makes no alignment assumption, and every bit pattern is a valid u32.
    let raw = unsafe { buf.as_ptr().add(offset).cast::<u32>().read_unaligned() };
    // `read_unaligned` reads native-endian; convert so the result is the same on every CPU.
    Some(u32::from_le(raw))
    // Alternative (and what you'd write in production, no unsafe at all):
    // buf.get(offset..end)?.try_into().ok().map(u32::from_le_bytes)
}

/// Return the index of `elem` inside `slice` if `elem` points *into* the slice
/// (same memory, not just equal value). Returns `None` for zero-sized `T`.
pub fn index_of_ref<T>(slice: &[T], elem: &T) -> Option<usize> {
    let size = size_of::<T>();
    if size == 0 {
        return None; // every element of a ZST slice has the same address
    }
    // Compare *addresses* only. `addr()` does not expose provenance, and we never turn
    // these integers back into pointers, so this is fully strict-provenance clean.
    let start = slice.as_ptr().addr();
    let target = ptr::from_ref(elem).addr();
    let offset = target.checked_sub(start)?;
    if offset % size != 0 {
        return None;
    }
    let idx = offset / size;
    (idx < slice.len()).then_some(idx)
}

/// Pack a flag into the lowest bit of a pointer to a `u64`. This works because a
/// `u64` is 8-aligned, so the 3 low bits of a valid pointer are always 0.
pub fn tag(p: *const u64, flag: bool) -> *const u64 {
    debug_assert!(p.is_aligned());
    // `map_addr` keeps provenance. `(p as usize | 1) as *const u64` would lose it.
    p.map_addr(|a| a | usize::from(flag))
}

/// Inverse of [`tag`]: recover the original pointer and the flag.
pub fn untag(p: *const u64) -> (*const u64, bool) {
    let flag = p.addr() & 1 == 1;
    (p.map_addr(|a| a & !1), flag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sum_empty_and_some() {
        assert_eq!(sum_via_ptr(&[]), 0);
        assert_eq!(sum_via_ptr(&[5]), 5);
        assert_eq!(sum_via_ptr(&[1, -2, 3, 40]), 42);
    }

    #[test]
    fn reverse_various_lengths() {
        let mut empty: [i32; 0] = [];
        reverse_in_place(&mut empty);
        let mut one = [1];
        reverse_in_place(&mut one);
        assert_eq!(one, [1]);
        let mut even = [1, 2, 3, 4];
        reverse_in_place(&mut even);
        assert_eq!(even, [4, 3, 2, 1]);
        let mut odd = [1, 2, 3, 4, 5];
        reverse_in_place(&mut odd);
        assert_eq!(odd, [5, 4, 3, 2, 1]);
    }

    #[test]
    fn reverse_non_copy() {
        let mut v = vec![String::from("a"), String::from("b"), String::from("c")];
        reverse_in_place(&mut v);
        assert_eq!(v, ["c", "b", "a"]);
    }

    #[test]
    fn u32_le_aligned_and_unaligned() {
        let buf = [0x78, 0x56, 0x34, 0x12, 0xAA, 0xBB];
        assert_eq!(u32_le_at(&buf, 0), Some(0x1234_5678));
        assert_eq!(u32_le_at(&buf, 1), Some(0xAA12_3456));
        assert_eq!(u32_le_at(&buf, 2), Some(0xBBAA_1234));
    }

    #[test]
    fn u32_le_out_of_bounds() {
        let buf = [1, 2, 3, 4];
        assert_eq!(u32_le_at(&buf, 1), None);
        assert_eq!(u32_le_at(&buf, 4), None);
        assert_eq!(u32_le_at(&buf, usize::MAX), None);
        assert_eq!(u32_le_at(&[], 0), None);
    }

    #[test]
    fn index_of_ref_finds_identity_not_equality() {
        let v = [10, 20, 30, 20];
        assert_eq!(index_of_ref(&v, &v[0]), Some(0));
        assert_eq!(index_of_ref(&v, &v[3]), Some(3));
        let outside = 20;
        assert_eq!(index_of_ref(&v, &outside), None);
        assert_eq!(index_of_ref(&v[..2], &v[2]), None);
        assert_eq!(index_of_ref(&v[1..], &v[0]), None);
    }

    #[test]
    fn index_of_ref_zst() {
        let units = [(), (), ()];
        assert_eq!(index_of_ref(&units, &units[1]), None);
    }

    #[test]
    fn tag_roundtrip_and_deref() {
        let x: u64 = 0xDEAD_BEEF;
        let p = &raw const x;
        for flag in [false, true] {
            let t = tag(p, flag);
            assert_eq!(t.addr() & 1, usize::from(flag));
            let (back, f) = untag(t);
            assert_eq!(f, flag);
            assert_eq!(back, p);
            // SAFETY: `back` has the address and provenance of `&x`, which is alive.
            assert_eq!(unsafe { *back }, 0xDEAD_BEEF);
        }
    }
}
