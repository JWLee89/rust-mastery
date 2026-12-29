//! Module 11 — Unsafe Rust, Memory Layout & Building std Types from Scratch (solutions).
#![allow(unused, dead_code)]

pub mod ex01_layout_predict;
pub mod ex02_raw_pointers;
pub mod ex03_split_at_mut;
pub mod ex04_safe_abstraction;
pub mod ex05_repr_and_bytes;
pub mod ex06_maybe_uninit;
pub mod ex07_manually_drop;
pub mod ex08_alloc_layout;
pub mod ex09_mybox;
pub mod ex10_myvec;
pub mod ex11_myvec_into_iter;
pub mod ex12_myrc;
pub mod ex13_bump_arena;
pub mod ex14_arrayvec;
pub mod ex15_slice_iter;
pub mod ex16_send_sync;
pub mod ex17_ffi;
pub mod ex18_cells_and_statics;

/// Fixed versions of every file in `broken/`, compiled (and clippy-checked) as part of this crate.
#[path = "../broken_fixed/mod.rs"]
pub mod broken_fixed;
