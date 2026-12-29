//! Module 08 — Smart Pointers, Interior Mutability & Data Structures (solutions).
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

/// Fixed versions of every file in `broken/`, compiled (and clippy-checked) as part of this crate.
#[path = "../broken_fixed/mod.rs"]
pub mod broken_fixed;
