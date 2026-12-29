//! # ex07: `ManuallyDrop`, `mem::forget` and taking a `Vec` apart ★★★
//!
//! **Goal:** control *exactly* when destructors run, take a `Vec` apart into raw parts
//! and rebuild it, and get the panic-safety story right by leaking instead of
//! double-dropping.
//!
//! **Concepts:** `ManuallyDrop<T>`, `ManuallyDrop::take`/`drop`, `Vec::from_raw_parts`,
//! "leak amplification" (set `len = 0` first), layout compatibility, scope guards.
//!
//! **Hints (progressive):**
//! 1. `let mut v = ManuallyDrop::new(v);` stops `v`'s destructor from running. Then
//!    `v.as_mut_ptr()`, `v.len()`, `v.capacity()` are the raw parts.
//! 2. `map_in_place`: assert at runtime (or in a `const` block) that `T` and `U` have the
//!    same size and alignment. The allocation was made for `Layout::array::<T>(cap)`,
//!    and freeing it as `U` needs the exact same layout.
//! 3. Read each `T` out with `ptr::read`, call `f`, write the `U` with `ptr::write`.
//!    If `f` panics, the buffer holds some `U`s, one moved-out hole, and some `T`s.
//!    You can't safely drop that. Leaking it all is allowed (leaks are safe), so make
//!    sure nothing owns the buffer while `f` runs.
//! 4. `Defer::cancel` must drop the closure *without calling it*. Wrap `self` in
//!    `ManuallyDrop` (so `Defer::drop` won't run) and drop the field by hand.
//!
//! Run: `cargo test -p m11-exercises ex07`

use std::mem::{ManuallyDrop, align_of, size_of};
use std::ptr;

/// Transform every element of `v` from `T` to `U`, reusing the allocation.
/// Panics (before doing anything) unless `T` and `U` have identical size and alignment.
/// If `f` panics, all elements and the buffer are leaked (never double-dropped).
pub fn map_in_place<T, U>(v: Vec<T>, mut f: impl FnMut(T) -> U) -> Vec<U> {
    assert!(
        size_of::<T>() == size_of::<U>() && align_of::<T>() == align_of::<U>(),
        "map_in_place requires identical layouts"
    );
    // From here on, nobody owns the buffer except our raw parts. If `f` panics, it
    // all leaks: safe, if wasteful. (std's in-place collect does the same trick, plus a
    // guard that drops the finished `U` prefix and the `T` suffix.)
    let mut v = ManuallyDrop::new(v);
    let (ptr, len, cap) = (v.as_mut_ptr(), v.len(), v.capacity());
    for i in 0..len {
        // SAFETY: `i < len`, so slot `i` holds an initialized `T`. We read it out (now
        // the slot is logically uninit) and immediately write a `U` back. `T` and `U`
        // have the same size/align, so a `*mut U` to the same slot is aligned and fits.
        unsafe {
            let slot = ptr.add(i);
            let t = slot.read();
            slot.cast::<U>().write(f(t));
        }
    }
    // SAFETY: `ptr` came from a Vec with capacity `cap`; layouts of T and U are equal, so
    // `Layout::array::<U>(cap) == Layout::array::<T>(cap)` and the allocator gets back
    // what it handed out. All `len` slots now hold initialized `U`s.
    unsafe { Vec::from_raw_parts(ptr.cast::<U>(), len, cap) }
    // Fun fact: `v.into_iter().map(f).collect::<Vec<U>>()` already reuses the
    // allocation in std when layouts match (the "in-place iteration" specialization).
}

/// Run a closure when this guard goes out of scope (including during unwinding),
/// unless it's cancelled.
pub struct Defer<F: FnOnce()> {
    f: ManuallyDrop<F>,
}

impl<F: FnOnce()> Defer<F> {
    pub fn new(f: F) -> Self {
        Defer {
            f: ManuallyDrop::new(f),
        }
    }

    /// Disarm: the closure is dropped (its captures are released) but never called.
    pub fn cancel(self) {
        let mut this = ManuallyDrop::new(self); // Defer::drop will not run now
        // SAFETY: `this.f` is initialized and, because `this` is ManuallyDrop, nobody
        // else will drop or take it again.
        unsafe { ManuallyDrop::drop(&mut this.f) };
    }
}

impl<F: FnOnce()> Drop for Defer<F> {
    fn drop(&mut self) {
        // We need the closure *by value* to call an `FnOnce`, but `drop` only has `&mut self`.
        // SAFETY: `drop` runs at most once and nothing touches `self.f` afterwards, so
        // moving out of it here can't lead to a double use.
        let f = unsafe { ManuallyDrop::take(&mut self.f) };
        f();
    }
    // Why not `Option<F>` + `take()`? That works too, with zero unsafe, at the cost of a
    // discriminant check and maybe a byte of size. Pick `Option` unless profiling says otherwise.
}

/// Helper used in the tests: swap two values without `mem::swap`, using `ptr::read`/`write`
/// and `copy_nonoverlapping`: what `mem::swap` does internally.
pub fn swap_by_hand<T>(a: &mut T, b: &mut T) {
    // SAFETY: `a` and `b` are distinct live `&mut` (the borrow checker guarantees it).
    // `tmp` is a bitwise copy of *a; after `write`s, each value has exactly one owner
    // again, and `tmp` is consumed by the last `write`, so nothing is dropped twice.
    unsafe {
        let tmp = ptr::read(a);
        ptr::copy_nonoverlapping(b, a, 1);
        ptr::write(b, tmp);
    }
    // With `let tmp = ptr::read(a); *a = ptr::read(b); *b = tmp;` the assignment `*a = ..`
    // would DROP the old *a, which `tmp` also owns, so the value gets dropped twice.
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn map_in_place_reuses_allocation() {
        let v: Vec<u32> = vec![1, 2, 3, 4];
        let before = v.as_ptr().addr();
        let out: Vec<f32> = map_in_place(v, |x| x as f32 * 0.5);
        assert_eq!(out, [0.5, 1.0, 1.5, 2.0]);
        assert_eq!(out.as_ptr().addr(), before);
    }

    #[test]
    fn map_in_place_with_heap_types() {
        let v = vec![String::from("a"), String::from("bb")];
        // String and Vec<u8> are both (ptr, cap, len): 24 bytes, align 8.
        let out: Vec<Vec<u8>> = map_in_place(v, |s| (s + "!").into_bytes());
        assert_eq!(out[0], b"a!");
        assert_eq!(out[1], b"bb!");
    }

    #[test]
    fn map_in_place_empty_and_capacity_kept() {
        let mut v: Vec<i64> = Vec::with_capacity(10);
        v.push(-1);
        let out: Vec<u64> = map_in_place(v, |x| x.unsigned_abs());
        assert_eq!(out, [1]);
        assert!(out.capacity() >= 10);
        let e: Vec<u8> = map_in_place(Vec::<i8>::new(), |x| x as u8);
        assert!(e.is_empty());
    }

    #[test]
    #[should_panic(expected = "identical layouts")]
    fn map_in_place_rejects_size_mismatch() {
        let _: Vec<u64> = map_in_place(vec![1u32], u64::from);
    }

    #[test]
    #[cfg_attr(miri, ignore)] // leaks on purpose (the documented panic behaviour); Miri flags leaks
    fn map_in_place_panic_does_not_double_drop() {
        // If this test finishes (no abort / no Miri error), nothing was double-dropped.
        let r = catch_unwind(|| {
            let v = vec![String::from("x"), String::from("y"), String::from("z")];
            let _: Vec<String> = map_in_place(v, |s| {
                if s == "y" {
                    panic!("boom")
                }
                s.to_uppercase()
            });
        });
        assert!(r.is_err());
    }

    #[test]
    fn defer_runs_at_scope_end() {
        let log = RefCell::new(Vec::new());
        {
            let _g = Defer::new(|| log.borrow_mut().push("deferred"));
            log.borrow_mut().push("body");
        }
        assert_eq!(*log.borrow(), ["body", "deferred"]);
    }

    #[test]
    fn defer_runs_on_panic() {
        let ran = Cell::new(false);
        let r = catch_unwind(AssertUnwindSafe(|| {
            let _g = Defer::new(|| ran.set(true));
            panic!("unwind");
        }));
        assert!(r.is_err());
        assert!(ran.get());
    }

    #[test]
    fn defer_cancel_drops_captures_without_calling() {
        let called = Cell::new(false);
        let token = std::rc::Rc::new(());
        let captured = token.clone();
        let called_ref = &called;
        let g = Defer::new(move || {
            let _keep = &captured;
            called_ref.set(true);
        });
        assert_eq!(std::rc::Rc::strong_count(&token), 2);
        g.cancel();
        assert!(!called.get());
        assert_eq!(std::rc::Rc::strong_count(&token), 1, "closure must be dropped");
    }

    #[test]
    fn swap_by_hand_strings() {
        let mut a = String::from("left");
        let mut b = String::from("right");
        swap_by_hand(&mut a, &mut b);
        assert_eq!((a.as_str(), b.as_str()), ("right", "left"));
    }
}
