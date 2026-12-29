//! b07 — `transmute` between types whose sizes depend on a generic parameter (E0512)
//!
//! Task: finish building the array from `[MaybeUninit<T>; N]` without `transmute`.
//! Run:  rustc --edition 2024 --crate-type lib broken/b07_generic_transmute.rs
//!
//! Hint 1: `transmute` checks sizes *before* monomorphization; with a generic `N` the
//!         compiler cannot prove both sides have the same size, even though they always do.
//! Hint 2: Read the whole array out through a cast pointer:
//!         `arr.as_ptr().cast::<[T; N]>().read()`. Explain why that is not a double drop.

use std::mem::{self, MaybeUninit};

pub fn filled<T: Clone, const N: usize>(value: T) -> [T; N] {
    let mut arr: [MaybeUninit<T>; N] = [const { MaybeUninit::uninit() }; N];
    for slot in &mut arr {
        slot.write(value.clone());
    }
    unsafe { mem::transmute::<[MaybeUninit<T>; N], [T; N]>(arr) }
}
