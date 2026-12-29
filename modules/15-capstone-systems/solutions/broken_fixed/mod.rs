//! Fixed versions of `modules/15-capstone-systems/broken/*.rs`.
//!
//! Each file keeps the original's name, shows the fix, and explains WHY the original was
//! rejected. They are compiled (and clippy-checked) as part of `m15-solutions`.

pub mod b01_recursive_ast;
pub mod b02_rc_across_threads;
pub mod b03_receiver_moved_into_workers;
pub mod b04_cache_get_or_insert;
pub mod b05_handler_not_dyn_compatible;
pub mod b06_non_exhaustive_command;
pub mod b07_tokens_borrow_local;
pub mod b08_spawn_borrows_routes;
