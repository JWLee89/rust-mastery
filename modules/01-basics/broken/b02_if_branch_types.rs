// Make it compile (E0308). Both branches of an `if` *expression* must have the same type.
// Keep the function signature; return 0 for the "no discount" case.
// Run: rustc --edition 2024 --crate-type lib broken/b02_if_branch_types.rs

pub fn discount_percent(total_cents: u64) -> u64 {
    let pct = if total_cents >= 10_000 { 10 } else { "none" };
    pct
}
