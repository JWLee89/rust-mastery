//! Module 07 — Lifetimes Deep Dive & Winning Against the Borrow Checker (exercises).
//!
//! Every exercise compiles but its tests fail (`todo!()`) until you implement it.
//! Run one exercise: `cargo test -p m07-exercises ex04`.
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
