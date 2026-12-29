//! # Exercise 15 — Predict the output: casts, overflow, floats, division (★★)
//!
//! **Goal:** know the exact semantics of numeric operations that trip up engineers coming from
//! C, Java, Python or JavaScript. Every snippet below compiles; most contain a surprise.
//!
//! Same rules as exercise 01: read `snippet_*`, write your answer in `predict_*` **without
//! running anything**, then run the tests. For each miss, add a one-line comment saying why.
//!
//! **Concepts:** integer `as` truncation and sign reinterpretation, float→int saturation, NaN,
//! signed division/remainder rounding, `rem_euclid`, wrapping ops, `u8 as char`, `-0.0`.
//!
//! **Hints:**
//! 1. Integer→integer `as` keeps the low bits (two's complement reinterpretation).
//! 2. Float→integer `as` rounds toward zero and saturates; NaN becomes 0.
//! 3. In Rust, `/` and `%` on signed integers round toward zero (like C, unlike Python).
//!
//! **Run:** `cargo test -p m01-exercises ex15`

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::eq_op
)]

use std::hint::black_box;

// `black_box` stops the compiler from constant-folding (and rejecting) obviously-overflowing
// code, so the snippets behave like they would on runtime values.

pub fn snippet_a() -> u8 {
    let x: i32 = black_box(-1);
    x as u8
}

pub fn snippet_b() -> i8 {
    let x: u8 = black_box(130);
    x as i8
}

pub fn snippet_c() -> i32 {
    let f: f64 = black_box(-7.9);
    f as i32
}

pub fn snippet_d() -> (u8, i32) {
    let big: f64 = black_box(1e10);
    let nan: f64 = black_box(f64::NAN);
    (big as u8, nan as i32)
}

pub fn snippet_e() -> (i32, i32, i32) {
    let a: i32 = black_box(-7);
    (a / 2, a % 3, a.rem_euclid(3))
}

pub fn snippet_f() -> u8 {
    let x: u8 = black_box(200);
    x.wrapping_add(100).wrapping_mul(3)
}

pub fn snippet_g() -> bool {
    let nan = black_box(f64::NAN);
    // How many of these four are true? Return whether *any* is true.
    nan == nan || nan < 1.0 || nan > 1.0 || nan >= nan
}

pub fn snippet_h() -> char {
    let b: u8 = black_box(0x41 + 25);
    b as char
}

pub fn snippet_i() -> (bool, bool) {
    let z = black_box(0.0f64);
    let nz = black_box(-0.0f64);
    (z == nz, z.total_cmp(&nz).is_eq())
}

pub fn snippet_j() -> i64 {
    let x: i32 = black_box(i32::MAX);
    // Which happens first: the addition, or the widening?
    i64::from(x) + 1
}

pub fn snippet_k() -> u32 {
    let c = black_box('🦀');
    c as u32 - 0x1F900
}

pub fn snippet_l() -> f32 {
    let n: i32 = black_box(16_777_217); // 2^24 + 1
    n as f32 - 16_777_216.0
}

// ---------------------------------------------------------------------------
// Your predictions
// ---------------------------------------------------------------------------

pub fn predict_a() -> u8 {
    255 // -1 is all ones in two's complement; the low 8 bits are 0xFF
}

pub fn predict_b() -> i8 {
    -126 // 130 = 0b1000_0010, reinterpreted as signed: 130 - 256
}

pub fn predict_c() -> i32 {
    -7 // float→int truncates toward zero, it does not floor
}

pub fn predict_d() -> (u8, i32) {
    (255, 0) // float→int saturates at the target's bounds; NaN → 0 (since Rust 1.45)
}

pub fn predict_e() -> (i32, i32, i32) {
    (-3, -1, 2) // `/` truncates toward zero, `%` takes the dividend's sign; rem_euclid is ≥ 0
}

pub fn predict_f() -> u8 {
    132 // 200+100 = 300 mod 256 = 44; 44*3 = 132 (fits)
}

pub fn predict_g() -> bool {
    false // every comparison involving NaN is false (only `!=` is true)
}

pub fn predict_h() -> char {
    'Z' // 0x41 is 'A'; +25 is 'Z'
}

pub fn predict_i() -> (bool, bool) {
    (true, false) // IEEE `==` says 0.0 == -0.0; total order distinguishes them
}

pub fn predict_j() -> i64 {
    2_147_483_648 // widening happens first, then the add is done in i64
}

pub fn predict_k() -> u32 {
    0x80 // '🦀' is U+1F980
}

pub fn predict_l() -> f32 {
    0.0 // f32 has a 24-bit significand: 2^24 + 1 rounds to 2^24
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex15_a_negative_to_unsigned() {
        assert_eq!(predict_a(), snippet_a());
    }

    #[test]
    fn ex15_b_unsigned_to_signed() {
        assert_eq!(predict_b(), snippet_b());
    }

    #[test]
    fn ex15_c_float_truncation() {
        assert_eq!(predict_c(), snippet_c());
    }

    #[test]
    fn ex15_d_float_saturation_and_nan() {
        assert_eq!(predict_d(), snippet_d());
    }

    #[test]
    fn ex15_e_signed_division() {
        assert_eq!(predict_e(), snippet_e());
    }

    #[test]
    fn ex15_f_wrapping_chain() {
        assert_eq!(predict_f(), snippet_f());
    }

    #[test]
    fn ex15_g_nan_comparisons() {
        assert_eq!(predict_g(), snippet_g());
    }

    #[test]
    fn ex15_h_byte_to_char() {
        assert_eq!(predict_h(), snippet_h());
    }

    #[test]
    fn ex15_i_signed_zero() {
        assert_eq!(predict_i(), snippet_i());
    }

    #[test]
    fn ex15_j_widen_then_add() {
        assert_eq!(predict_j(), snippet_j());
    }

    #[test]
    fn ex15_k_char_code_point() {
        assert_eq!(predict_k(), snippet_k());
    }

    #[test]
    fn ex15_l_f32_precision() {
        assert_eq!(predict_l(), snippet_l());
    }
}
