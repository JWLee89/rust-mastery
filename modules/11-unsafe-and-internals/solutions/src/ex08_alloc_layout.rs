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
    assert!(align.is_power_of_two(), "alignment must be a power of two");
    let mask = align - 1;
    // `x + mask` might overflow; checked_add turns that into None.
    Some(x.checked_add(mask)? & !mask)
    // std has `usize::next_multiple_of` (any divisor, panics on overflow in debug) and
    // `checked_next_multiple_of`. The mask form is what allocators use: no division.
}

/// Compute the layout of a `#[repr(C)]` struct with the given fields, in order, plus
/// each field's offset. This is precisely the algorithm the Reference specifies for repr(C).
pub fn repr_c_layout(fields: &[Layout]) -> Result<(Layout, Vec<usize>), LayoutError> {
    let mut acc = Layout::from_size_align(0, 1)?;
    let mut offsets = Vec::with_capacity(fields.len());
    for &field in fields {
        let (next, offset) = acc.extend(field)?;
        acc = next;
        offsets.push(offset);
    }
    // Trailing padding: size must be a multiple of align so `[S; N]` stays aligned.
    Ok((acc.pad_to_align(), offsets))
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
        let layout = Layout::from_size_align(size, align).ok()?;
        let ptr = if size == 0 {
            // Dangling but non-null and aligned: valid for zero-sized reads/writes.
            // SAFETY: `align` is a nonzero power of two (Layout checked), so non-null.
            unsafe { NonNull::new_unchecked(ptr::without_provenance_mut(align)) }
        } else {
            // SAFETY: layout has nonzero size.
            let raw = unsafe { alloc::alloc_zeroed(layout) };
            NonNull::new(raw).unwrap_or_else(|| alloc::handle_alloc_error(layout))
        };
        Some(RawBuf { ptr, layout })
    }

    pub fn len(&self) -> usize {
        self.layout.size()
    }

    pub fn is_empty(&self) -> bool {
        self.layout.size() == 0
    }

    pub fn align(&self) -> usize {
        self.layout.align()
    }

    pub fn as_ptr(&self) -> *const u8 {
        self.ptr.as_ptr()
    }

    pub fn as_slice(&self) -> &[u8] {
        // SAFETY: `ptr` is valid for `len` initialized bytes (zeroed at alloc, new tail
        // zeroed on grow) for as long as `self` is borrowed. For len 0, a dangling aligned
        // pointer is explicitly allowed by `from_raw_parts`.
        unsafe { slice::from_raw_parts(self.ptr.as_ptr(), self.len()) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: as above, and `&mut self` guarantees uniqueness.
        unsafe { slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len()) }
    }

    /// Grow (or shrink) to `new_size` bytes, keeping existing contents. New bytes are zero.
    pub fn resize(&mut self, new_size: usize) {
        let old = self.layout;
        if new_size == old.size() {
            return;
        }
        let new_layout = Layout::from_size_align(new_size, old.align()).expect("size overflow");
        let new_ptr = match (old.size(), new_size) {
            // Shrinking to zero: free and go dangling.
            (_, 0) => {
                // SAFETY: old.size() != 0 here (else new_size == old.size() returned early),
                // so `ptr` came from the global allocator with layout `old`.
                unsafe { alloc::dealloc(self.ptr.as_ptr(), old) };
                // SAFETY: align is nonzero.
                unsafe { NonNull::new_unchecked(ptr::without_provenance_mut(old.align())) }
            }
            // Growing from zero: a fresh allocation (realloc needs a real block).
            (0, _) => {
                // SAFETY: new_size != 0.
                let raw = unsafe { alloc::alloc_zeroed(new_layout) };
                NonNull::new(raw).unwrap_or_else(|| alloc::handle_alloc_error(new_layout))
            }
            (old_size, _) => {
                // SAFETY: `ptr` was allocated with layout `old`; new_size is nonzero and
                // `Layout::from_size_align` already checked it doesn't overflow isize
                // when rounded up to align.
                let raw = unsafe { alloc::realloc(self.ptr.as_ptr(), old, new_size) };
                let p = NonNull::new(raw).unwrap_or_else(|| alloc::handle_alloc_error(new_layout));
                if new_size > old_size {
                    // realloc leaves the new tail uninitialized: zero it to keep our
                    // invariant "all `len` bytes are initialized".
                    // SAFETY: `[old_size, new_size)` is inside the new block.
                    unsafe { p.as_ptr().add(old_size).write_bytes(0, new_size - old_size) };
                }
                p
            }
        };
        self.ptr = new_ptr;
        self.layout = new_layout;
    }
}

impl Drop for RawBuf {
    fn drop(&mut self) {
        if self.layout.size() != 0 {
            // SAFETY: nonzero-size buffers always come from the global allocator with
            // exactly `self.layout` (kept in sync by `new`/`resize`).
            unsafe { alloc::dealloc(self.ptr.as_ptr(), self.layout) };
        }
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
