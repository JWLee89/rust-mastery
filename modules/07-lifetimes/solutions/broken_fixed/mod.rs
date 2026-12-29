//! Fixed versions of `modules/07-lifetimes/broken/*.rs`.
//!
//! Each file keeps the original's name, shows the fix, and explains WHY the original was rejected.
//! They are compiled as part of `m07-solutions`, so every fix is checked by rustc and clippy.

pub mod b01_missing_lifetime;
pub mod b02_return_local;
pub mod b03_does_not_live_long_enough;
pub mod b04_wrong_link;
pub mod b05_struct_outlives_data;
pub mod b06_push_while_iterating;
pub mod b07_two_mut_elements;
pub mod b08_getter_borrows_all;
pub mod b09_nll_problem_case_3;
pub mod b10_thread_needs_static;
pub mod b11_mut_invariance;
pub mod b12_closure_returns_ref;
pub mod b13_self_referential;
pub mod b14_strsplit_one_lifetime;
pub mod b15_lending_iterator;
pub mod b16_entry_vs_double_borrow;
pub mod b17_cursor_last_mut;
