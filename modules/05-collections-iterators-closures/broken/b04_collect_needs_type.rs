// Make it compile: parse numbers and sum the valid ones.
// Run: rustc --edition 2024 --crate-type lib broken/b04_collect_needs_type.rs
// Expected error: E0282 (type annotations needed) -- `collect` can build MANY types.

pub fn sum_valid(input: &str) -> i64 {
    let nums = input
        .split(',')
        .filter_map(|s| s.trim().parse::<i64>().ok())
        .collect();
    nums.iter().sum()
}
