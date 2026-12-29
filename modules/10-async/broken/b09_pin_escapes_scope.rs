// Make it compile: a helper that returns a pinned future ready for polling.
// Run: rustc --edition 2024 --crate-type lib broken/b09_pin_escapes_scope.rs
// Expected error: E0515 (cannot return value referencing temporary value) — `pin!` pins the
// future in the CURRENT stack frame, so the `Pin<&mut _>` cannot outlive the function.
// Goal: return something that owns the pinned future. What is the cost of your fix?

use std::future::Future;
use std::pin::{Pin, pin};

pub fn make_pinned(n: u32) -> Pin<&'static mut dyn Future<Output = u32>> {
    pin!(async move { n + 1 })
}
