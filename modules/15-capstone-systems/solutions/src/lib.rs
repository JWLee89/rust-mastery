//! Module 15 — Capstone: Build Real Systems by Hand (solutions).
//!
//! Every file keeps the exact tests of its exercise twin and explains *why* each design
//! choice was made. `broken_fixed` holds the fixed versions of `../broken/*.rs`.
pub mod ex01_ring_buffer;
pub mod ex02_token_bucket;
pub mod ex03_lru_cache;
pub mod ex04_trie_autocomplete;
pub mod ex05_regex_matcher;
pub mod ex06_consistent_hash;
pub mod ex07_resp_parser;
pub mod ex08_command_parser;
pub mod ex09_kv_engine;
pub mod ex10_lexer;
pub mod ex11_pratt_parser;
pub mod ex12_evaluator;
pub mod ex13_bytecode_vm;
pub mod ex14_log_record;
pub mod ex15_log_kv_store;
pub mod ex16_thread_pool;
pub mod ex17_http_parser;

/// Fixed versions of every file in `broken/`, compiled (and clippy-checked) as part of this crate.
#[path = "../broken_fixed/mod.rs"]
pub mod broken_fixed;
