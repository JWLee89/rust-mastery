// Make it compile (E0381). Rust tracks initialization along every control-flow path.
// Rewrite so `label` is bound to the value of an `if` expression (no `let x;` at all).
// Run: rustc --edition 2024 --crate-type lib broken/b09_maybe_uninit.rs

pub fn parity_label(n: i64) -> &'static str {
    let label;
    if n % 2 == 0 {
        label = "even";
    } else if n % 2 == 1 {
        label = "odd";
    }
    label
}
