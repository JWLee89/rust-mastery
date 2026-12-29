// Make it compile: poll an async block once with a no-op waker.
// Run: rustc --edition 2024 --crate-type lib broken/b04_pin_new_on_async_block.rs
// Expected error: E0277 — the async block "cannot be unpinned" (`Pin::new` requires `Unpin`).
// Goal: fix it two ways: with `std::pin::pin!` (stack) and with `Box::pin` (heap).
// Explain why the compiler refuses `Pin::new` for this type but accepts it for `ready(5)`.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

pub fn poll_once() -> Poll<u32> {
    let mut fut = async {
        let x = std::future::ready(5).await;
        x * 2
    };
    let mut cx = Context::from_waker(Waker::noop());
    Pin::new(&mut fut).poll(&mut cx)
}
