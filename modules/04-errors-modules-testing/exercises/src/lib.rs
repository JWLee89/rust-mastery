//! # Module 04 — Error Handling, Modules, Crates & Testing (exercises)
//!
//! Every `exNN_*` module is a self-contained exercise. The crate itself is also
//! a teaching artifact:
//!
//! * `ex10_module_tree` uses the modern *non-`mod.rs`* file layout
//!   (`src/ex10_module_tree.rs` + `src/ex10_module_tree/*.rs`).
//! * `tests/` holds integration tests that can only see the **public** API.
//! * `src/bin/mgrep_args.rs` is a second crate (a binary) that links against
//!   this library — the "thin `main`, fat `lib`" pattern.
//! * `ex14_doc_tests` contains doc tests, run by `cargo test --doc`.

#![allow(unused, dead_code)]

pub mod ex01_panic_or_result;
pub mod ex02_question_mark;
pub mod ex03_custom_error_enum;
pub mod ex04_from_conversions;
pub mod ex05_source_chain;
pub mod ex06_box_dyn_error;
pub mod ex07_opaque_error_kind;
pub mod ex08_context_ext;
pub mod ex09_config_parser;
pub mod ex10_module_tree;
pub mod ex11_predict_the_output;
pub mod ex12_panics_and_result_tests;
pub mod ex13_write_tests_mutants;
pub mod ex14_doc_tests;
pub mod ex15_cli_parser;
pub mod ex16_error_report;
