//! Shared helpers for integration tests.
//!
//! Why `tests/common/mod.rs` and not `tests/common.rs`? Cargo compiles every
//! `tests/*.rs` file as its *own* test crate. A `tests/common.rs` would show
//! up as an (empty) test binary in the output; files in subdirectories are
//! not treated as test crates, so each test file pulls this in with
//! `mod common;`.

// Each test crate uses a different subset of these helpers.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Path to a file in `tests/fixtures/`. `CARGO_MANIFEST_DIR` is set by Cargo at
/// compile time to the package root, so this works from any working directory.
pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// A file in the OS temp dir that is deleted when dropped (RAII cleanup, even
/// if the test panics). Tests run in parallel threads, so names must be unique.
pub struct TempFile {
    path: PathBuf,
}

impl TempFile {
    pub fn with_contents(contents: &str) -> TempFile {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("m04-test-{}-{}.ini", std::process::id(), n));
        fs::write(&path, contents).expect("failed to write temp file");
        TempFile { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        // Ignore errors: a leftover temp file must not turn into a panic
        // during unwinding (which would abort the test process).
        let _ = fs::remove_file(&self.path);
    }
}

/// All messages in an error's `source()` chain, top first.
pub fn chain_messages(err: &(dyn std::error::Error + 'static)) -> Vec<String> {
    std::iter::successors(Some(err), |&e| e.source())
        .map(ToString::to_string)
        .collect()
}
