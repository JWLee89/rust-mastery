//! # ex13: A bump arena allocator ★★★★
//!
//! **Goal:** build a tiny `bumpalo`: allocation is "round the pointer up to the
//! alignment, check it fits, advance the pointer". Many objects, one free at the end.
//! This is how compilers, game engines and request-scoped servers make allocation
//! nearly free.
//!
//! ```text
//!   chunk (from the global allocator)
//!   +------+---+--------+----------+------------------------------+
//!   | u8   |pad| u32    | [u16; 3] |           free               |
//!   +------+---+--------+----------+------------------------------+
//!   ^start                         ^ptr (bump)                    ^end
//!   alloc(layout): aligned = align_up(ptr, layout.align())
//!                  if aligned + size <= end { ptr = aligned + size } else { new chunk }
//! ```
//!
//! **Concepts:** `Layout`, alignment math on *addresses* with strict provenance
//! (`addr`, `add`), interior mutability (`Cell`) so `alloc(&self)` can hand out many
//! `&mut T` at once, lifetimes tying results to the arena, leaking destructors on
//! purpose (safe), freeing chunks in `Drop`.
//!
//! **Hints (progressive):**
//! 1. State: `ptr: Cell<*mut u8>`, `end: Cell<*mut u8>`, `chunks: RefCell<Vec<(NonNull<u8>,
//!    Layout)>>`. A fresh arena has no chunk (`ptr == end == null`).
//! 2. Compute padding as `align_up(ptr.addr(), align) - ptr.addr()` and get the aligned
//!    pointer as `ptr.add(padding)`, so it keeps the chunk's provenance. Compare
//!    `padding + size` against `end.addr() - ptr.addr()` (the remaining bytes).
//! 3. A new chunk must be big enough for the request even after aligning:
//!    `max(chunk_size, size + align)`. Allocate it with alignment 16.
//! 4. Zero-sized requests never need memory: return a dangling pointer with the right
//!    alignment (`ptr::without_provenance_mut(align)`).
//! 5. Values put in the arena are **never dropped** (like `bumpalo`). That's a leak,
//!    not UB, so `alloc<T>` can still be a safe function.
//!
//! Run: `cargo test -p m11-exercises ex13`

use std::alloc::{self, Layout};
use std::cell::{Cell, RefCell};
use std::ptr::{self, NonNull};

pub struct Arena {
    ptr: Cell<*mut u8>,
    end: Cell<*mut u8>,
    chunks: RefCell<Vec<(NonNull<u8>, Layout)>>,
    chunk_size: usize,
    allocated: Cell<usize>,
}

const CHUNK_ALIGN: usize = 16;

impl Arena {
    /// `chunk_size` is the default size of each chunk requested from the system.
    pub fn new(chunk_size: usize) -> Arena {
        todo!()
    }

    /// Number of chunks obtained from the global allocator so far.
    pub fn chunk_count(&self) -> usize {
        todo!()
    }

    /// Total bytes handed out (excluding alignment padding).
    pub fn allocated_bytes(&self) -> usize {
        todo!()
    }

    /// The core: return a pointer to `layout.size()` writable bytes aligned to `layout.align()`.
    pub fn alloc_layout(&self, layout: Layout) -> NonNull<u8> {
        todo!()
    }

    fn try_bump(&self, size: usize, align: usize) -> Option<NonNull<u8>> {
        todo!()
    }

    fn new_chunk(&self, size: usize, align: usize) {
        todo!()
    }

    /// Move `value` into the arena and return a mutable reference to it. The value's
    /// destructor will never run.
    #[allow(clippy::mut_from_ref)] // the whole point of an arena; each allocation is disjoint
    pub fn alloc<T>(&self, value: T) -> &mut T {
        todo!()
    }

    /// Copy a slice into the arena.
    #[allow(clippy::mut_from_ref)]
    pub fn alloc_slice_copy<T: Copy>(&self, src: &[T]) -> &mut [T] {
        todo!()
    }

    /// Copy a string into the arena.
    #[allow(clippy::mut_from_ref)]
    pub fn alloc_str(&self, s: &str) -> &mut str {
        todo!()
    }

    /// Free every chunk except the most recent one and start over at its beginning.
    /// `&mut self` proves no reference into the arena is still alive.
    pub fn reset(&mut self) {
        todo!()
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        // TODO: implement. (Left empty instead of todo!(): a panic inside Drop
        // while a failing test unwinds would abort the whole test binary.)
    }
}

// Alternative approaches: bump *downward* (bumpalo does: `ptr = (ptr - size) & !(align-1)`
// is one subtraction and one mask, slightly fewer instructions). For typed arenas that do
// run destructors, see `typed-arena` (it keeps `Vec<T>` chunks and drops them in `Drop`).

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloc_values_of_mixed_types_and_alignments() {
        let arena = Arena::new(64);
        let a = arena.alloc(1u8);
        let b = arena.alloc(0x1122_3344u32);
        let c = arena.alloc(7u64);
        let d = arena.alloc([1u16, 2, 3]);
        *a += 1;
        *c *= 6;
        assert_eq!((*a, *b, *c, *d), (2, 0x1122_3344, 42, [1, 2, 3]));
        assert_eq!(ptr::from_ref(b).addr() % 4, 0);
        assert_eq!(ptr::from_ref(c).addr() % 8, 0);
        assert_eq!(arena.chunk_count(), 1);
        assert_eq!(arena.allocated_bytes(), 1 + 4 + 8 + 6);
    }

    #[test]
    fn many_live_mut_refs_at_once() {
        let arena = Arena::new(1024);
        let refs: Vec<&mut usize> = (0..100).map(|i| arena.alloc(i)).collect();
        for r in refs {
            *r *= 2;
        }
    }

    #[test]
    fn allocations_are_disjoint() {
        let arena = Arena::new(32);
        let xs: Vec<&mut u64> = (0..20).map(|i| arena.alloc(i)).collect();
        for (i, x) in xs.iter().enumerate() {
            assert_eq!(**x, i as u64);
        }
        let mut addrs: Vec<usize> = xs.iter().map(|x| ptr::from_ref(&**x).addr()).collect();
        addrs.sort_unstable();
        assert!(addrs.windows(2).all(|w| w[1] - w[0] >= 8));
    }

    #[test]
    fn grows_new_chunks_when_full() {
        let arena = Arena::new(16);
        for i in 0..10u64 {
            arena.alloc(i);
        }
        assert!(arena.chunk_count() >= 5);
    }

    #[test]
    fn oversized_request_gets_its_own_chunk() {
        let arena = Arena::new(8);
        let big = arena.alloc([7u8; 100]);
        assert_eq!(big.len(), 100);
        assert!(big.iter().all(|&b| b == 7));
    }

    #[test]
    fn high_alignment_request() {
        #[repr(align(64))]
        struct Line([u8; 64]);
        let arena = Arena::new(16);
        arena.alloc(1u8);
        let l = arena.alloc(Line([3; 64]));
        assert_eq!(ptr::from_ref(l).addr() % 64, 0);
        assert_eq!(l.0[63], 3);
    }

    #[test]
    fn zero_sized_allocations_use_no_memory() {
        let arena = Arena::new(16);
        let u = arena.alloc(());
        *u = ();
        let empty: &mut [u32] = arena.alloc_slice_copy(&[]);
        assert!(empty.is_empty());
        assert_eq!(arena.chunk_count(), 0);
    }

    #[test]
    fn slices_and_strs() {
        let arena = Arena::new(64);
        let s = arena.alloc_slice_copy(&[1, 2, 3, 4]);
        s[0] = 10;
        let t = arena.alloc_str("hello");
        t.make_ascii_uppercase();
        assert_eq!(s, [10, 2, 3, 4]);
        assert_eq!(t, "HELLO");
    }

    #[test]
    fn heap_values_are_leaked_not_double_freed() {
        // Destructors never run, so a String left in the arena would leak its heap
        // buffer (Miri reports leaks). Taking it back out leaves an empty, non-allocating
        // String behind, so this test is leak-free.
        let arena = Arena::new(64);
        let s = arena.alloc(String::from("owned"));
        s.push('!');
        assert_eq!(s, "owned!");
        drop(std::mem::take(s));
    }

    #[test]
    fn reset_reuses_last_chunk() {
        let mut arena = Arena::new(16);
        for i in 0..10u64 {
            arena.alloc(i);
        }
        arena.reset();
        assert_eq!(arena.chunk_count(), 1);
        assert_eq!(arena.allocated_bytes(), 0);
        let x = arena.alloc(5u64);
        assert_eq!(*x, 5);
        assert_eq!(arena.chunk_count(), 1);
    }

    #[test]
    fn reset_on_empty_arena_is_fine() {
        let mut arena = Arena::new(16);
        arena.reset();
        assert_eq!(arena.chunk_count(), 0);
        assert_eq!(*arena.alloc(1u8), 1);
    }
}
