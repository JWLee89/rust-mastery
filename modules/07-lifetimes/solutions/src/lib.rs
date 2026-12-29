//! Module 07 — Lifetimes Deep Dive & Winning Against the Borrow Checker (solutions).
#![allow(unused, dead_code)]

pub mod ex01_longest;
pub mod ex02_elision;
pub mod ex03_excerpt;
pub mod ex04_tokenizer;
pub mod ex05_kv_parser;
pub mod ex06_split_borrows;
pub mod ex07_str_split;
pub mod ex08_static;
pub mod ex09_bounds_and_capture;
pub mod ex10_returning_iterators;
pub mod ex11_hrtb;
pub mod ex12_variance;
pub mod ex13_arena_graph;
pub mod ex14_cache_entry;
pub mod ex15_polonius_workarounds;

/// Fixed versions of every file in `broken/`, compiled (and clippy-checked) as part of this crate.
#[path = "../broken_fixed/mod.rs"]
pub mod broken_fixed;
