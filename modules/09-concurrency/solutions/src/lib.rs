//! Module 09 — Fearless Concurrency: Threads, Sync, Atomics (solutions).
#![allow(unused, dead_code)]

pub mod ex01_spawn_join;
pub mod ex02_scoped_parallel_sum;
pub mod ex03_send_sync_predict;
pub mod ex04_arc_mutex_poison;
pub mod ex05_word_count_channels;
pub mod ex06_sync_channel_pipeline;
pub mod ex07_barrier_phases;
pub mod ex08_atomic_stats;
pub mod ex09_cache_padded;
pub mod ex10_cas_loops;
pub mod ex11_spinlock;
pub mod ex12_bounded_queue;
pub mod ex13_oneshot;
pub mod ex14_rwlock_cache;
pub mod ex15_semaphore;
pub mod ex16_thread_pool;
pub mod ex17_dining_philosophers;
pub mod ex18_parallel_merge_sort;
pub mod ex19_park_event;

/// Fixed versions of every file in `broken/`, compiled (and clippy-checked) as part of this crate.
#[path = "../broken_fixed/mod.rs"]
pub mod broken_fixed;
