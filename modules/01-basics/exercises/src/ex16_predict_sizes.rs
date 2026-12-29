//! # Exercise 16 — Predict the size: `size_of` and `align_of` (★★)
//!
//! **Goal:** be able to state, without running code, how many bytes common types occupy and
//! why. This is the foundation for reasoning about cache usage, struct layout (module 03),
//! fat pointers (module 02) and `repr` (module 11).
//!
//! For each `predict_*` return the value you expect from `std::mem::size_of::<T>()` (or
//! `align_of`) **on a 64-bit target** (x86_64 or aarch64). Then run the tests.
//!
//! **Concepts:** scalar sizes, `char` is 4 bytes, `()` and `[T; 0]` are zero-sized,
//! `usize` = pointer width, array size = N × size_of::<T>(), tuple padding and field
//! reordering, alignment, `Option<&T>` niche optimization (preview).
//!
//! **Hints:**
//! 1. Size is always a multiple of alignment.
//! 2. Rust may reorder tuple/struct fields to minimize padding (unlike C), but cannot remove
//!    padding needed to round the size up to the alignment.
//! 3. A reference can never be null, so `Option<&T>` can use null as `None`.
//!
//! **Run:** `cargo test -p m01-exercises ex16`

// No import needed: `size_of`, `align_of` and `size_of_val` are in the prelude since Rust 1.80.

pub fn predict_char() -> usize {
    todo!("write your prediction")
}

pub fn predict_bool() -> usize {
    todo!("write your prediction")
}

pub fn predict_unit() -> usize {
    todo!("write your prediction")
}

pub fn predict_usize() -> usize {
    todo!("write your prediction")
}

pub fn predict_u128_align() -> usize {
    todo!("write your prediction")
}

pub fn predict_array_u16_5() -> usize {
    todo!("write your prediction")
}

pub fn predict_array_zero() -> usize {
    todo!("write your prediction")
}

pub fn predict_tuple_u8_u32() -> usize {
    todo!("write your prediction")
}

pub fn predict_tuple_u8_u64_u8() -> usize {
    todo!("write your prediction")
}

pub fn predict_tuple_u8_u16_u8() -> usize {
    todo!("write your prediction")
}

pub fn predict_ref_u64() -> usize {
    todo!("write your prediction")
}

pub fn predict_option_ref_u64() -> usize {
    todo!("write your prediction")
}

pub fn predict_option_u32() -> usize {
    todo!("write your prediction")
}

pub fn predict_nested_array() -> usize {
    todo!("write your prediction")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex16_scalars() {
        assert_eq!(predict_char(), size_of::<char>());
        assert_eq!(predict_bool(), size_of::<bool>());
        assert_eq!(predict_unit(), size_of::<()>());
        assert_eq!(predict_usize(), size_of::<usize>());
    }

    #[test]
    fn ex16_u128_alignment() {
        assert_eq!(predict_u128_align(), align_of::<u128>());
    }

    #[test]
    fn ex16_arrays() {
        assert_eq!(predict_array_u16_5(), size_of::<[u16; 5]>());
        assert_eq!(predict_array_zero(), size_of::<[u64; 0]>());
        assert_eq!(predict_nested_array(), size_of::<[[u8; 3]; 8]>());
    }

    #[test]
    fn ex16_tuples_and_padding() {
        assert_eq!(predict_tuple_u8_u32(), size_of::<(u8, u32)>());
        assert_eq!(predict_tuple_u8_u64_u8(), size_of::<(u8, u64, u8)>());
        assert_eq!(predict_tuple_u8_u16_u8(), size_of::<(u8, u16, u8)>());
    }

    #[test]
    fn ex16_references_and_options() {
        assert_eq!(predict_ref_u64(), size_of::<&u64>());
        assert_eq!(predict_option_ref_u64(), size_of::<Option<&u64>>());
        assert_eq!(predict_option_u32(), size_of::<Option<u32>>());
    }
}
