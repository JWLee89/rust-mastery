//! # ex07 — `OnceCell`, `LazyCell`, `OnceLock`, `LazyLock`: initialize exactly once
//!
//! **Difficulty:** ★★
//!
//! **Goal:** a process-wide configuration set once at startup (`OnceLock`), a lazily built
//! lookup table (`LazyLock`), and a lazily computed field inside a struct (`OnceCell`).
//!
//! **Concepts:** write-once cells hand out `&T` forever after initialization, so they need no
//! borrow flag and no guard. The `Cell` versions are `!Sync` (single thread), the `Lock`
//! versions are `Sync` and block other threads during initialization. `static` items need
//! `Sync` types, so `static X: OnceCell<..>` is rejected but `static X: OnceLock<..>` works.
//!
//! **Hints:**
//! 1. `init_config(c)` is `CONFIG.set(c)`, which returns `Err(c)` if the cell was already set.
//! 2. `config()` is `CONFIG.get_or_init(Config::default)`.
//! 3. `static KEYWORDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| [...].into_iter().collect());`
//! 4. `Document::word_count`: `*self.words.get_or_init(|| { self.computed.set(..); ... })`.
//! 5. `init_once_across_threads`: share a `&OnceLock<u64>` with `std::thread::scope`.
//!
//! **Run:** `cargo test -p m08-exercises ex07`

use std::cell::{Cell, LazyCell, OnceCell};
use std::collections::HashSet;
use std::sync::{LazyLock, OnceLock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub name: String,
    pub verbose: bool,
    pub workers: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config { name: "default".into(), verbose: false, workers: 4 }
    }
}

/// The global. `OnceLock<Config>` is `Sync` because `Config: Send + Sync`, so it may be a `static`.
/// No `unsafe`, no `static mut`, no lazy_static/once_cell crate needed (both are in std now).
static CONFIG: OnceLock<Config> = OnceLock::new();

/// Sets the global config. Succeeds only the first time; afterwards returns the rejected value.
pub fn init_config(c: Config) -> Result<(), Config> {
    todo!()
}

/// Returns the global config, initializing it with `Config::default()` if nobody set it.
pub fn config() -> &'static Config {
    todo!()
}

/// Built on first access, by whichever thread gets there first.
/// TODO: build a `HashSet` of these ten words:
/// `fn let match impl trait struct enum mod use pub`.
static KEYWORDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| todo!());

pub fn is_keyword(word: &str) -> bool {
    todo!()
}

/// A document whose word count is computed lazily, at most once, behind `&self`.
#[derive(Debug)]
pub struct Document {
    text: String,
    words: OnceCell<usize>,
    /// How many times the expensive computation actually ran (for tests).
    computed: Cell<u32>,
}

impl Document {
    pub fn new(text: impl Into<String>) -> Self {
        Document { text: text.into(), words: OnceCell::new(), computed: Cell::new(0) }
    }

    pub fn word_count(&self) -> usize {
        todo!()
    }

    pub fn times_computed(&self) -> u32 {
        todo!()
    }

    /// Changing the text invalidates the cache. With `&mut self` we can reset the cell.
    pub fn set_text(&mut self, text: impl Into<String>) {
        todo!()
    }
}

/// Runs `init` lazily through a `LazyCell` and returns `(value_read_twice_sum, init_calls)`.
/// `init` must run exactly once even though the value is read twice.
pub fn lazy_cell_demo(calls: &Cell<u32>) -> (u64, u32) {
    todo!()
}

/// Spawns `n` scoped threads that all call `cell.get_or_init(...)`. The initializer must run
/// only once. Returns the values every thread observed.
pub fn init_once_across_threads(cell: &OnceLock<u64>, n: usize, runs: &std::sync::atomic::AtomicU32) -> Vec<u64> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    // The global can be initialized only once per process, and tests share the process, so the
    // whole lifecycle lives in ONE test.
    #[test]
    fn global_config_lifecycle() {
        let custom = Config { name: "prod".into(), verbose: true, workers: 16 };
        assert_eq!(init_config(custom.clone()), Ok(()));
        assert_eq!(config(), &custom);
        let again = Config::default();
        assert_eq!(init_config(again.clone()), Err(again), "second init must be rejected");
        let a: &'static Config = config();
        let b: &'static Config = config();
        assert!(std::ptr::eq(a, b), "always the same instance");
    }

    #[test]
    fn keywords() {
        assert!(is_keyword("fn"));
        assert!(is_keyword("match"));
        assert!(!is_keyword("function"));
        assert!(!is_keyword(""));
    }

    #[test]
    fn document_counts_once() {
        let d = Document::new("the quick  brown fox");
        assert_eq!(d.times_computed(), 0, "lazy: nothing computed at construction");
        assert_eq!(d.word_count(), 4);
        assert_eq!(d.word_count(), 4);
        assert_eq!(d.times_computed(), 1);
    }

    #[test]
    fn document_invalidation() {
        let mut d = Document::new("a b");
        assert_eq!(d.word_count(), 2);
        d.set_text("one two three");
        assert_eq!(d.word_count(), 3);
        assert_eq!(d.times_computed(), 2);
    }

    #[test]
    fn lazy_cell_runs_once() {
        let calls = Cell::new(0);
        assert_eq!(lazy_cell_demo(&calls), (42, 1));
    }

    #[test]
    fn once_lock_across_threads() {
        let cell = OnceLock::new();
        let runs = AtomicU32::new(0);
        let seen = init_once_across_threads(&cell, 8, &runs);
        assert_eq!(runs.load(Ordering::Relaxed), 1);
        assert_eq!(seen.len(), 8);
        let v = *cell.get().unwrap();
        assert!(seen.iter().all(|&x| x == v), "every thread sees the winner's value");
    }
}
