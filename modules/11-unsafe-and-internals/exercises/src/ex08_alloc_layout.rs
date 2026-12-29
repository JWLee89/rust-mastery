//! # ex08: `Layout` and the raw allocator API ★★
//!
//! **Goal:** compute layouts the way the compiler does, and manage a raw heap buffer
//! with `alloc`/`realloc`/`dealloc`, including the zero-size edge case.
//!
//! **Concepts:** `Layout::new/array/from_size_align/extend/pad_to_align`, power-of-two
//! alignment math, `std::alloc::{alloc_zeroed, realloc, dealloc, handle_alloc_error}`,
//! `NonNull::dangling`-style zero-size allocations, RAII ownership of raw memory.
//!
//! **Hints (progressive):**
//! 1. `align_up(x, a)` for power-of-two `a` is `(x + a - 1) & !(a - 1)`. Use checked
//!    arithmetic so huge `x` returns `None` instead of wrapping.
//! 2. `repr_c_layout`: start from `Layout::from_size_align(0, 1)`, then for each field
//!    `let (new, offset) = acc.extend(field)?;`. At the end, call `pad_to_align()`.
//! 3. The global allocator must never be called with size 0 (that's UB). For a
//!    zero-size `RawBuf`, use a dangling, well-aligned pointer and skip alloc/dealloc.
//!    `ptr::without_provenance_mut(align)` gives a non-null, aligned, dangling pointer.
//! 4. `realloc(ptr, old_layout, new_size)` takes the *old* layout. The new layout is
//!    `old.align()` + `new_size`. A null return means failure (the old block is intact).
//!
//! Run: `cargo test -p m11-exercises ex08`

use std::alloc::{self, Layout, LayoutError};
use std::ptr::{self, NonNull};
use std::slice;

/// Round `x` up to a multiple of `align` (a power of two). `None` on overflow.
pub fn align_up(x: usize, align: usize) -> Option<usize> {
    todo!()
}

/// Compute the layout of a `#[repr(C)]` struct with the given fields, in order, plus
/// each field's offset. This is precisely the algorithm the Reference specifies for repr(C).
pub fn repr_c_layout(fields: &[Layout]) -> Result<(Layout, Vec<usize>), LayoutError> {
    todo!()
}

/// An owned, zero-initialized, growable byte buffer with a fixed alignment.
pub struct RawBuf {
    ptr: NonNull<u8>,
    layout: Layout,
}

impl RawBuf {
    /// Allocate `size` zeroed bytes aligned to `align`. Returns `None` if the
    /// size/align combination is invalid. Aborts via `handle_alloc_error` on OOM.
    pub fn new(size: usize, align: usize) -> Option<RawBuf> {
        todo!()
    }

    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    pub fn align(&self) -> usize {
        todo!()
    }

    pub fn as_ptr(&self) -> *const u8 {
        todo!()
    }

    pub fn as_slice(&self) -> &[u8] {
        todo!()
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        todo!()
    }

    /// Grow (or shrink) to `new_size` bytes, keeping existing contents. New bytes are zero.
    pub fn resize(&mut self, new_size: usize) {
        todo!()
    }
}

impl Drop for RawBuf {
    fn drop(&mut self) {
        // TODO: implement. (Left empty instead of todo!(): a panic inside Drop
        // while a failing test unwinds would abort the whole test binary.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn align_up_basics() {
        assert_eq!(align_up(0, 8), Some(0));
        assert_eq!(align_up(1, 8), Some(8));
        assert_eq!(align_up(8, 8), Some(8));
        assert_eq!(align_up(9, 8), Some(16));
        assert_eq!(align_up(13, 1), Some(13));
        assert_eq!(align_up(usize::MAX, 2), None);
        assert_eq!(align_up(usize::MAX - 7, 8), Some(usize::MAX - 7));
    }

    #[test]
    #[should_panic]
    fn align_up_rejects_non_power_of_two() {
        let _ = align_up(5, 3);
    }

    #[repr(C)]
    struct S1 {
        a: u8,
        b: u32,
        c: u16,
    }

    #[repr(C)]
    struct S2 {
        a: u16,
        b: u64,
        c: [u8; 3],
    }

    #[test]
    fn repr_c_matches_compiler() {
        let (l, offs) =
            repr_c_layout(&[Layout::new::<u8>(), Layout::new::<u32>(), Layout::new::<u16>()])
                .unwrap();
        assert_eq!(l, Layout::new::<S1>());
        assert_eq!(offs, [offset_of!(S1, a), offset_of!(S1, b), offset_of!(S1, c)]);

        let (l, offs) = repr_c_layout(&[
            Layout::new::<u16>(),
            Layout::new::<u64>(),
            Layout::new::<[u8; 3]>(),
        ])
        .unwrap();
        assert_eq!(l, Layout::new::<S2>());
        assert_eq!(offs, [offset_of!(S2, a), offset_of!(S2, b), offset_of!(S2, c)]);
    }

    #[test]
    fn repr_c_empty_struct() {
        let (l, offs) = repr_c_layout(&[]).unwrap();
        assert_eq!((l.size(), l.align()), (0, 1));
        assert!(offs.is_empty());
    }

    #[test]
    fn rawbuf_zeroed_and_aligned() {
        let b = RawBuf::new(100, 64).unwrap();
        assert_eq!(b.len(), 100);
        assert_eq!(b.as_ptr().addr() % 64, 0);
        assert!(b.as_slice().iter().all(|&x| x == 0));
    }

    #[test]
    fn rawbuf_invalid_layouts() {
        assert!(RawBuf::new(8, 3).is_none());
        assert!(RawBuf::new(8, 0).is_none());
        assert!(RawBuf::new(usize::MAX, 8).is_none());
    }

    #[test]
    fn rawbuf_write_grow_shrink() {
        let mut b = RawBuf::new(4, 8).unwrap();
        b.as_mut_slice().copy_from_slice(&[1, 2, 3, 4]);
        b.resize(10);
        assert_eq!(b.as_slice(), [1, 2, 3, 4, 0, 0, 0, 0, 0, 0]);
        assert_eq!(b.as_ptr().addr() % 8, 0);
        b.resize(2);
        assert_eq!(b.as_slice(), [1, 2]);
    }

    #[test]
    fn rawbuf_zero_size_transitions() {
        let mut b = RawBuf::new(0, 16).unwrap();
        assert!(b.is_empty());
        assert_eq!(b.as_slice(), &[] as &[u8]);
        assert_eq!(b.as_ptr().addr() % 16, 0);
        b.resize(3);
        b.as_mut_slice()[2] = 9;
        assert_eq!(b.as_slice(), [0, 0, 9]);
        b.resize(0);
        assert!(b.is_empty());
        assert_eq!(b.align(), 16);
    }
}
