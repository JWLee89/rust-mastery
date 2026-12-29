//! b09 — E0515: returning a `Pin<&mut _>` created by `pin!`.
//!
//! **Why it fails:** `pin!(fut)` moves `fut` into a hidden temporary in the *current stack
//! frame* and gives you `Pin<&mut _>` pointing at it. Returning that reference would leave it
//! dangling once the frame is popped, so the borrow checker refuses.
//!
//! **Fix:** return an owning pinned pointer, `Pin<Box<dyn Future<Output = u32>>>` via
//! `Box::pin`. Cost: one heap allocation (and dynamic dispatch for `dyn`). If the caller can pin
//! it themselves, even better: return `impl Future<Output = u32>` and let them choose `pin!` or
//! `Box::pin` (zero cost).

use std::future::Future;
use std::pin::Pin;

pub fn make_pinned(n: u32) -> Pin<Box<dyn Future<Output = u32>>> {
    Box::pin(async move { n + 1 })
}

/// Same as `-> impl Future<Output = u32>` (clippy::manual_async_fn prefers this spelling).
pub async fn make_unpinned(n: u32) -> u32 {
    n + 1
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_work() {
        assert_eq!(super::super::drive(super::make_pinned(1)), 2);
        assert_eq!(super::super::drive(super::make_unpinned(1)), 2);
    }
}
