//! Module 15 — Capstone: Build Real Systems by Hand (exercises).
//!
//! Every exercise compiles but its tests fail (`todo!()`) until you implement it.
//! Run one exercise: `cargo test -p m15-exercises ex07`.
//!
//! Several exercises build on each other, exactly like the layers of a real system:
//! - Redis core:   ex07 (RESP) -> ex08 (commands) -> ex09 (engine)
//! - Interpreter:  ex10 (lexer) -> ex11 (Pratt parser) -> ex12 (tree-walker) -> ex13 (VM)
//! - KV store:     ex14 (record format + CRC) -> ex15 (log-structured store)
//!
//! Do them in order within each chain.
#![allow(unused, dead_code)]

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
