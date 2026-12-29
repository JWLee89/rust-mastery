// Make it compile: a generic "largest element" helper.
// Run: rustc --edition 2024 --crate-type lib broken/b01_missing_bound.rs
// Expected error: E0369 (binary operation `>` cannot be applied to type `&T`)
// Goal: add the WEAKEST bound that works (it must still accept `&[f64]`), and do not add
// `Copy` or `Clone`: return a reference instead of a value.

pub fn largest<T>(items: &[T]) -> Option<&T> {
    let mut best = items.first()?;
    for x in items {
        if x > best {
            best = x;
        }
    }
    Some(best)
}
