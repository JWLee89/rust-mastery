//! # ex01: Predict the layout ★
//!
//! **Goal:** build an exact, *predictive* model of how Rust lays out types in memory.
//! Every `predict_*` function returns `(size, align)` in bytes for one type below.
//! Fill each one in **on paper first** (draw the boxes), then run the tests.
//! Explain every miss to yourself before moving on.
//!
//! **Concepts:** `size_of`/`align_of`, padding, `repr(Rust)` field reordering vs
//! `repr(C)` declaration order, `repr(transparent)`, `repr(u8)`, `repr(packed)`,
//! `repr(align(N))`, unions, niche optimization (`Option<Box<T>>`), fat pointers, ZSTs,
//! `offset_of!`.
//!
//! **Hints (progressive):**
//! 1. A type's alignment is the max alignment of its fields. Its size is always a
//!    multiple of its alignment (so arrays of it stay aligned).
//! 2. `repr(C)`: lay fields out in declaration order, insert padding before each field
//!    to reach its alignment, then pad the end up to the struct's alignment.
//! 3. `repr(Rust)` may reorder fields; in practice it sorts by decreasing alignment,
//!    which minimizes padding. (This is not a guarantee, only what rustc does today.)
//! 4. Niche: `Box`, `&T`, `NonNull`, `NonZero*`, `bool`, `char` and fieldless enums have
//!    invalid bit patterns, and `Option` can use one of them as its `None`.
//!
//! These answers assume a 64-bit target (pointers are 8 bytes), like x86_64 or aarch64.
//!
//! Run: `cargo test -p m11-exercises ex01`

#![allow(dead_code)]

use std::fmt::Debug;

pub struct Mixed {
    pub a: u8,
    pub b: u32,
    pub c: u16,
}

#[repr(C)]
pub struct MixedC {
    pub a: u8,
    pub b: u32,
    pub c: u16,
}

#[repr(C)]
pub struct Wide {
    pub a: u8,
    pub b: u64,
    pub c: u8,
}

#[repr(C)]
pub union Bits {
    pub a: u8,
    pub b: u32,
    pub c: [u8; 5],
}

#[repr(C, packed)]
pub struct Packed {
    pub a: u8,
    pub b: u32,
}

#[repr(C, align(16))]
pub struct CacheAligned(pub u8);

#[repr(transparent)]
pub struct Meters(pub f64);

#[repr(u8)]
pub enum Small {
    A,
    B,
    C,
}

pub enum Shape {
    Circle(f32),
    Rect(f32, f32),
}

pub struct Marker;

// Each answer below has the derivation as a comment. Draw it yourself before reading.

/// `Mixed` (repr(Rust)): rustc reorders to b(u32) c(u16) a(u8) => 4+2+1 = 7, padded to 8.
pub fn predict_mixed() -> (usize, usize) {
    (8, 4)
}

/// `MixedC`: a@0, pad 3, b@4..8, c@8..10, tail pad to a multiple of 4 => 12.
pub fn predict_mixed_c() -> (usize, usize) {
    (12, 4)
}

/// Field offsets of `MixedC`: (a, b, c).
pub fn predict_mixed_c_offsets() -> (usize, usize, usize) {
    (0, 4, 8)
}

/// `Wide`: a@0, pad 7, b@8..16, c@16, tail pad 7 => 24. Declaration order costs 14
/// bytes of padding here; reordering by hand to (b, a, c) would give 16.
pub fn predict_wide() -> (usize, usize) {
    (24, 8)
}

/// `(u8, u64, u8)`: tuples are repr(Rust), so the two u8s get packed after the u64 => 16.
pub fn predict_tuple() -> (usize, usize) {
    (16, 8)
}

/// `Bits`: a union is as big as its largest field (5) rounded up to its alignment (4) => 8.
pub fn predict_union() -> (usize, usize) {
    (8, 4)
}

/// `Packed`: no padding at all, alignment drops to 1 => 5. (Taking `&p.b` is an error.)
pub fn predict_packed() -> (usize, usize) {
    (5, 1)
}

/// `CacheAligned`: align(16) forces alignment 16, and size rounds up to 16.
pub fn predict_cache_aligned() -> (usize, usize) {
    (16, 16)
}

/// `Meters`: repr(transparent) guarantees the exact layout (and ABI) of the f64.
pub fn predict_meters() -> (usize, usize) {
    (8, 8)
}

/// `Small` (repr(u8), 3 variants): the discriminant is a u8 => 1.
pub fn predict_small() -> (usize, usize) {
    (1, 1)
}

/// `Option<Small>`: values 3..=255 are invalid for `Small`, so `None` uses one => still 1.
pub fn predict_option_small() -> (usize, usize) {
    (1, 1)
}

/// `Shape`: largest payload is 2*f32 = 8, plus a tag; f32 has no niche => 4 + 8 = 12.
pub fn predict_shape() -> (usize, usize) {
    (12, 4)
}

/// `Option<Box<u64>>`: Box is never null, so `None` is the null pointer => 8.
pub fn predict_option_box() -> (usize, usize) {
    (8, 8)
}

/// `Option<u64>`: every u64 bit pattern is valid, so we need a separate tag,
/// padded to 8 => 16.
pub fn predict_option_u64() -> (usize, usize) {
    (16, 8)
}

/// `&[u32]`: fat pointer = (data ptr, len) => 16.
pub fn predict_slice_ref() -> (usize, usize) {
    (16, 8)
}

/// `&dyn Debug`: fat pointer = (data ptr, vtable ptr) => 16.
pub fn predict_dyn_ref() -> (usize, usize) {
    (16, 8)
}

/// `Marker` (unit struct): a zero-sized type with alignment 1.
pub fn predict_marker() -> (usize, usize) {
    (0, 1)
}

/// `[Marker; 1000]`: 1000 * 0 = 0. Arrays of ZSTs take no space.
pub fn predict_marker_array() -> (usize, usize) {
    (0, 1)
}

/// `Option<char>`: char is valid only up to 0x10FFFF (minus surrogates); niche => 4.
pub fn predict_option_char() -> (usize, usize) {
    (4, 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    fn layout<T>() -> (usize, usize) {
        (size_of::<T>(), align_of::<T>())
    }

    #[test]
    fn mixed_rust_repr() {
        assert_eq!(predict_mixed(), layout::<Mixed>());
    }

    #[test]
    fn mixed_c_repr() {
        assert_eq!(predict_mixed_c(), layout::<MixedC>());
    }

    #[test]
    fn mixed_c_offsets() {
        let actual = (
            offset_of!(MixedC, a),
            offset_of!(MixedC, b),
            offset_of!(MixedC, c),
        );
        assert_eq!(predict_mixed_c_offsets(), actual);
    }

    #[test]
    fn wide_c_repr() {
        assert_eq!(predict_wide(), layout::<Wide>());
    }

    #[test]
    fn tuple() {
        assert_eq!(predict_tuple(), layout::<(u8, u64, u8)>());
    }

    #[test]
    fn union_bits() {
        assert_eq!(predict_union(), layout::<Bits>());
    }

    #[test]
    fn packed() {
        assert_eq!(predict_packed(), layout::<Packed>());
    }

    #[test]
    fn cache_aligned() {
        assert_eq!(predict_cache_aligned(), layout::<CacheAligned>());
    }

    #[test]
    fn transparent() {
        assert_eq!(predict_meters(), layout::<Meters>());
    }

    #[test]
    fn repr_u8_enum_and_its_option() {
        assert_eq!(predict_small(), layout::<Small>());
        assert_eq!(predict_option_small(), layout::<Option<Small>>());
    }

    #[test]
    fn data_carrying_enum() {
        assert_eq!(predict_shape(), layout::<Shape>());
    }

    #[test]
    fn niches() {
        assert_eq!(predict_option_box(), layout::<Option<Box<u64>>>());
        assert_eq!(predict_option_u64(), layout::<Option<u64>>());
        assert_eq!(predict_option_char(), layout::<Option<char>>());
    }

    #[test]
    fn fat_pointers() {
        assert_eq!(predict_slice_ref(), layout::<&[u32]>());
        assert_eq!(predict_dyn_ref(), layout::<&dyn Debug>());
    }

    #[test]
    fn zero_sized_types() {
        assert_eq!(predict_marker(), layout::<Marker>());
        assert_eq!(predict_marker_array(), layout::<[Marker; 1000]>());
    }
}
