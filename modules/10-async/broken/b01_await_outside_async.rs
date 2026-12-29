// Make it compile: `total` should add the outputs of two futures.
// Run: rustc --edition 2024 --crate-type lib broken/b01_await_outside_async.rs
// Expected error: E0728 (`await` is only allowed inside `async` functions and blocks)
// Goal: find TWO fixes: (a) make `total` itself async; (b) keep `total` synchronous and
// return a future instead. Which one lets a non-async caller decide when the work runs?

use std::future::{Future, ready};

pub fn total() -> u32 {
    let a = ready(1).await;
    let b = ready(2).await;
    a + b
}

pub fn use_it() -> impl Future<Output = u32> {
    ready(0)
}
