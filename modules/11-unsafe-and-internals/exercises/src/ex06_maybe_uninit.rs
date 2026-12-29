//! # ex06: `MaybeUninit` and panic safety ★★★
//!
//! **Goal:** initialize memory element by element without ever reading (or dropping!)
//! uninitialized data, including when user code panics halfway.
//!
//! **Concepts:** `MaybeUninit<T>`, `MaybeUninit<[T; N]>` vs `[MaybeUninit<T>; N]`,
//! `assume_init`, drop guards for panic safety, `Vec::spare_capacity_mut` + `set_len`.
//!
//! **Hints (progressive):**
//! 1. `let mut arr: [MaybeUninit<T>; N] = [const { MaybeUninit::uninit() }; N];`
//!    works for any `T` (the `const` block makes the repeat expression legal without
//!    `T: Copy`).
//! 2. You can't `transmute` `[MaybeUninit<T>; N]` to `[T; N]` when `N` is generic
//!    (E0512: the compiler can't prove the sizes are equal). Read it out instead:
//!    `arr.as_ptr().cast::<[T; N]>().read()`, then forget `arr`. (Or build a
//!    `MaybeUninit<[T; N]>` and write through `as_mut_ptr().cast::<T>()`.)
//! 3. Panic safety: if `f(i)` panics, elements `0..i` are initialized and must be dropped
//!    or they leak. A guard struct with `initialized: usize` whose `Drop` drops exactly
//!    that prefix does it. After success, `mem::forget` the guard.
//! 4. `spare_capacity_mut()` gives `&mut [MaybeUninit<u8>]`. Write into it, then
//!    `set_len`. Only after *every* new element is initialized.
//!
//! Run: `cargo test -p m11-exercises ex06`

use std::mem::{self, MaybeUninit};
use std::ptr;

/// `[0, 1, 4, 9, ...]` built in place, with no `Default`/`Copy` bound needed.
pub fn squares<const N: usize>() -> [u64; N] {
    todo!()
}

/// Our own `std::array::from_fn`: calls `f(0), f(1), ..., f(N-1)` in order.
/// If `f` panics, already-produced elements are dropped exactly once (no leaks, no
/// double drops, no drops of uninitialized slots).
pub fn array_from_fn<T, const N: usize>(mut f: impl FnMut(usize) -> T) -> [T; N] {
    todo!()
}

/// Append `n` bytes produced by `f(i)` to `v` without zero-filling first.
pub fn extend_with(v: &mut Vec<u8>, n: usize, mut f: impl FnMut(usize) -> u8) {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn squares_small_and_empty() {
        assert_eq!(squares::<5>(), [0, 1, 4, 9, 16]);
        assert_eq!(squares::<0>(), []);
        assert_eq!(squares::<100>()[99], 99 * 99);
    }

    #[test]
    fn from_fn_basic() {
        let a: [String; 3] = array_from_fn(|i| format!("#{i}"));
        assert_eq!(a, ["#0", "#1", "#2"]);
        let e: [Box<u8>; 0] = array_from_fn(|_| unreachable!());
        assert!(e.is_empty());
    }

    #[test]
    fn from_fn_calls_in_order() {
        let mut calls = Vec::new();
        let _: [(); 4] = array_from_fn(|i| calls.push(i));
        assert_eq!(calls, [0, 1, 2, 3]);
    }

    struct DropCounter<'a>(&'a Cell<usize>);
    impl Drop for DropCounter<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn from_fn_drops_everything_once_on_success() {
        let drops = Cell::new(0);
        {
            let _a: [DropCounter<'_>; 5] = array_from_fn(|_| DropCounter(&drops));
            assert_eq!(drops.get(), 0);
        }
        assert_eq!(drops.get(), 5);
    }

    #[test]
    fn from_fn_panic_drops_initialized_prefix_only() {
        let drops = Cell::new(0);
        let result = catch_unwind(AssertUnwindSafe(|| {
            let _a: [DropCounter<'_>; 6] = array_from_fn(|i| {
                if i == 3 {
                    panic!("boom");
                }
                DropCounter(&drops)
            });
        }));
        assert!(result.is_err());
        assert_eq!(drops.get(), 3, "exactly elements 0, 1, 2 must be dropped");
    }

    #[test]
    fn extend_with_appends() {
        let mut v = vec![9, 9];
        extend_with(&mut v, 4, |i| i as u8 * 2);
        assert_eq!(v, [9, 9, 0, 2, 4, 6]);
        extend_with(&mut v, 0, |_| unreachable!());
        assert_eq!(v.len(), 6);
    }

    #[test]
    fn extend_with_panic_leaves_vec_unchanged() {
        let mut v = vec![1, 2, 3];
        let r = catch_unwind(AssertUnwindSafe(|| {
            extend_with(&mut v, 10, |i| if i == 5 { panic!() } else { 7 })
        }));
        assert!(r.is_err());
        assert_eq!(v, [1, 2, 3]);
    }
}
