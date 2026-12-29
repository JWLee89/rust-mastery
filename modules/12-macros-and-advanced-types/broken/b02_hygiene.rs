// Make it compile: a macro that wants to increment a counter in the caller's scope.
// Run: rustc --edition 2024 --crate-type lib broken/b02_hygiene.rs
// Expected error: E0425 (cannot find value `count` in this scope)
// Goal: keep the macro, but make the identifier come from the *call site* (pass it in), so
// `bump!(count)` increments the caller's `count`. Explain in one sentence why the original fails.

macro_rules! bump {
    () => {
        count += 1;
    };
}

pub fn three() -> u32 {
    let mut count = 0;
    bump!();
    bump!();
    bump!();
    count
}
