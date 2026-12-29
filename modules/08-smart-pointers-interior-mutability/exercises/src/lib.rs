//! Module 08 — Smart Pointers, Interior Mutability & Data Structures (exercises).
//! Each file is self-contained. Run one with `cargo test -p m08-exercises exNN`.
//!
//! Heads-up: ex09, ex10, ex11 and ex14 each have a `*_does_not_overflow` test. Until you write
//! an iterative `Drop`, those tests overflow the stack, and a stack overflow aborts the whole
//! test binary, hiding every other result. Run the full crate with
//! `cargo test -p m08-exercises -- --skip overflow` until those `Drop` impls are done.
#![allow(unused, dead_code)]

pub mod ex01_box_recursive;
pub mod ex02_box_dyn;
pub mod ex03_rc_counter;
pub mod ex04_cell;
pub mod ex05_refcell_memo;
pub mod ex06_cow;
pub mod ex07_once;
pub mod ex08_drop_order;
pub mod ex09_stack_list;
pub mod ex10_persistent_list;
pub mod ex11_bst;
pub mod ex12_observer_weak;
pub mod ex13_tree_parent;
pub mod ex14_doubly_linked;
pub mod ex15_arena_tree;
pub mod ex16_arena_graph;
pub mod ex17_build_refcell;
