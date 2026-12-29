//! Provided helper (not an exercise), compiled only for tests: a counting global allocator.
//!
//! It wraps the system allocator and bumps a *thread-local* counter on every allocation, so
//! tests running in parallel on other threads do not disturb each other's counts. Tests use
//! [`count_allocs`] to assert things like "this parser performs zero heap allocations".
//!
//! This is the same trick crates like `dhat` / `stats_alloc` use, in ~30 lines.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    // `const` initialisation: no lazy init and no destructor, so touching it from inside the
    // allocator can never recurse into the allocator.
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

pub struct CountingAlloc;

// SAFETY: we forward every call unchanged to `System`, which upholds the GlobalAlloc contract.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.with(|c| c.set(c.get() + 1));
        // SAFETY: same contract as our caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` was allocated by `System` via `alloc`/`realloc` above.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // A growing Vec calls realloc: count it, it is a trip to the allocator.
        ALLOCS.with(|c| c.set(c.get() + 1));
        // SAFETY: same contract as our caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

/// Runs `f` and returns its result together with the number of allocations + reallocations
/// performed *on this thread* while it ran.
pub fn count_allocs<R>(f: impl FnOnce() -> R) -> (R, usize) {
    let before = ALLOCS.with(Cell::get);
    let r = f();
    let after = ALLOCS.with(Cell::get);
    (r, after - before)
}
