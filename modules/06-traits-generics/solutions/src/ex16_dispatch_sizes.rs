//! # ex16 — Predict the size: thin vs fat pointers, vtables, niches, ZSTs
//!
//! **Difficulty:** ★ (but think before typing!)
//!
//! **Goal:** Each `predict_*` function must return a **number literal** you worked out by
//! reasoning (assume a 64-bit target). Don't call `size_of` in your answers; the tests do that.
//! Then implement `data_ptr`, which extracts the data half of a fat `&dyn Debug` pointer, and
//! `distinct_types`, which counts concrete types behind `&dyn Any` references.
//!
//! **Concepts:** `&T` (thin, 8 bytes) vs `&dyn Trait` / `&[T]` / `&str` (fat, 16 bytes),
//! `Box<dyn Trait>`, null-pointer niche (`Option<&T>`, `Option<Box<dyn T>>`), ZSTs (`PhantomData`,
//! unit structs, non-capturing closures), function pointers, casting `*const dyn Trait` to
//! `*const ()` to drop the metadata.
//!
//! **Hints (progressive):**
//! 1. A pointer to a `Sized` type is one `usize`. A pointer to an unsized type carries metadata:
//!    a length for slices/`str`, a vtable pointer for `dyn Trait`.
//! 2. `Option` of a non-nullable pointer uses null as `None`: no extra space.
//! 3. `&&dyn Debug` points to a (sized!) fat pointer, so it's thin.
//! 4. `data_ptr`: cast `&dyn Debug` -> `*const dyn Debug` -> `*const ()`. Casting a fat raw
//!    pointer to a thin one drops the metadata. (There's no stable API to read the vtable half;
//!    `std::ptr::metadata` is unstable, and transmuting to `[usize; 2]` relies on unspecified layout.)
//! 5. `distinct_types`: `Any::type_id` is a vtable call, so it reports the *concrete* type.
//!    Collect, `sort_unstable`, `dedup`.
//!
//! **Run:** `cargo test -p m06-exercises ex16`

use std::fmt::Debug;

pub fn predict_ref_u64() -> usize {
    8
}
pub fn predict_ref_dyn_debug() -> usize {
    16
}
pub fn predict_box_dyn_debug() -> usize {
    16
}
pub fn predict_ref_slice_u8() -> usize {
    16
}
pub fn predict_ref_str() -> usize {
    16
}
pub fn predict_box_u64() -> usize {
    8
}
pub fn predict_option_ref_u64() -> usize {
    8
}
pub fn predict_option_box_dyn_debug() -> usize {
    16
}
pub fn predict_ref_ref_dyn_debug() -> usize {
    8
}
pub fn predict_phantom_data_string() -> usize {
    0
}
pub fn predict_fn_pointer() -> usize {
    8
}
/// Size of the closure `|x: u32| x + 1` (captures nothing).
pub fn predict_noncapturing_closure() -> usize {
    0
}
/// Size of the closure `move |x: u32| x + offset` where `offset: u64` is captured by value.
pub fn predict_capturing_closure() -> usize {
    8
}
/// `Vec<Box<dyn Debug>>` itself (not its heap buffer).
pub fn predict_vec_of_boxes() -> usize {
    24
}

/// Return the address of the concrete value behind a `&dyn Debug` (drop the vtable half).
pub fn data_ptr(d: &dyn Debug) -> *const () {
    // Casting a fat raw pointer to a thin one discards the metadata.
    d as *const dyn Debug as *const ()
}

/// Static vs dynamic dispatch: count how many *distinct* concrete types are in `items` by
/// comparing their `TypeId`s via `Any`. Needs `'static` items.
pub fn distinct_types(items: &[&dyn std::any::Any]) -> usize {
    let mut ids: Vec<std::any::TypeId> = items.iter().map(|a| (*a).type_id()).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::marker::PhantomData;
    use std::mem::size_of;
    use std::mem::size_of_val;

    #[test]
    fn thin_pointers() {
        assert_eq!(predict_ref_u64(), size_of::<&u64>());
        assert_eq!(predict_box_u64(), size_of::<Box<u64>>());
        assert_eq!(predict_ref_ref_dyn_debug(), size_of::<&&dyn Debug>());
        assert_eq!(predict_fn_pointer(), size_of::<fn(u32) -> u32>());
    }

    #[test]
    fn fat_pointers() {
        assert_eq!(predict_ref_dyn_debug(), size_of::<&dyn Debug>());
        assert_eq!(predict_box_dyn_debug(), size_of::<Box<dyn Debug>>());
        assert_eq!(predict_ref_slice_u8(), size_of::<&[u8]>());
        assert_eq!(predict_ref_str(), size_of::<&str>());
    }

    #[test]
    fn niches() {
        assert_eq!(predict_option_ref_u64(), size_of::<Option<&u64>>());
        assert_eq!(predict_option_box_dyn_debug(), size_of::<Option<Box<dyn Debug>>>());
    }

    #[test]
    fn zsts_and_closures() {
        assert_eq!(predict_phantom_data_string(), size_of::<PhantomData<String>>());
        let c = |x: u32| x + 1;
        assert_eq!(predict_noncapturing_closure(), size_of_val(&c));
        let offset: u64 = 10;
        let d = move |x: u32| u64::from(x) + offset;
        assert_eq!(predict_capturing_closure(), size_of_val(&d));
        assert_eq!(c(1) as u64 + d(1), 13);
    }

    #[test]
    fn vec_header() {
        assert_eq!(predict_vec_of_boxes(), size_of::<Vec<Box<dyn Debug>>>());
    }

    #[test]
    fn data_ptr_is_address_of_value() {
        let x = 1234u64;
        let s = String::from("hi");
        assert_eq!(data_ptr(&x), &x as *const u64 as *const ());
        assert_eq!(data_ptr(&s), &s as *const String as *const ());
    }

    #[test]
    fn distinct_type_count() {
        let (a, b, c, d) = (1u8, 2u8, "x", 3.0f64);
        assert_eq!(distinct_types(&[&a, &b, &c, &d]), 3);
        assert_eq!(distinct_types(&[]), 0);
    }
}
