//! Module 13 — Performance Engineering in Rust (exercises).
//!
//! Run one exercise: `cargo test -p m13-exercises ex01`
//! Run benchmarks (release!): `cargo test --release -p m13-exercises -- --ignored --nocapture bench`

#![allow(unused, dead_code)]

#[cfg(test)]
pub mod alloc_counter;
pub mod bench_util;
pub mod ex01_bench_harness;
pub mod ex02_word_count;
pub mod ex03_buffer_reuse;
pub mod ex04_capacity_and_shrink;
pub mod ex05_array_vec;
pub mod ex06_soa_particles;
pub mod ex07_dot_chunks_exact;
pub mod ex08_parse_bytes;
pub mod ex09_array_lookup;
pub mod ex10_search_small;
pub mod ex11_buffered_output;
pub mod ex12_precompute_memo;
pub mod ex13_bitset;
pub mod ex14_branchless;
pub mod ex15_fx_hash;
pub mod ex16_dispatch;
pub mod ex17_parallel;
pub mod ex18_flat_grid;
