//! b01 — E0728: `.await` outside an async context.
//!
//! **Why it fails:** `.await` means "if the child is `Pending`, suspend *this* computation and
//! return `Pending` to my caller". A plain `fn` has no state machine to suspend and no `Poll` to
//! return, so the compiler cannot desugar `.await` there.
//!
//! **Fix (a):** `async fn total() -> u32` — the caller gets a future.
//! **Fix (b):** keep a plain `fn` that *returns* a future (`-> impl Future<Output = u32>`) built
//! from an `async` block. This is the same type of thing as (a), but lets you run eager code
//! (validation, cloning arguments) before the lazy part. In both cases a non-async caller decides
//! when (and whether) the work runs by choosing when to poll it.

use std::future::{Future, ready};

pub async fn total() -> u32 {
    let a = ready(1).await;
    let b = ready(2).await;
    a + b
}

pub fn total_returning_future(bonus: u32) -> impl Future<Output = u32> {
    // Eager part: runs at call time, before anyone polls.
    let bonus = bonus.min(100);
    // Lazy part: runs on first poll. `move` because the future must own `bonus`.
    async move {
        let a = ready(1).await;
        let b = ready(2).await;
        a + b + bonus
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_fixes_agree() {
        assert_eq!(super::super::drive(super::total()), 3);
        assert_eq!(super::super::drive(super::total_returning_future(0)), 3);
        assert_eq!(super::super::drive(super::total_returning_future(500)), 103);
    }
}
