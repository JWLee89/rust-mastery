// Make it compile (E0571). Only one kind of loop can `break` with a value.
// Keep the semantics: return the first power of two that is >= n.
// Run: rustc --edition 2024 --crate-type lib broken/b05_while_break_value.rs

pub fn next_pow2(n: u64) -> u64 {
    let mut p = 1;
    let result = while p < u64::MAX {
        if p >= n {
            break p;
        }
        p *= 2;
    };
    result
}
