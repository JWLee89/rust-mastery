//! b04 — E0282: type annotations needed for `collect`.
//!
//! **Why it fails:** `collect` is generic over its return type (`B: FromIterator<Item>`):
//! `Vec<i64>`, `VecDeque<i64>`, `HashSet<i64>`, `BTreeSet<i64>`... all qualify. Nothing pins `B`
//! down, and calling `.iter()` on it doesn't help (many types have `iter`).
//!
//! **Fix:** annotate the binding (`let nums: Vec<_>`) or use the turbofish
//! (`.collect::<Vec<_>>()`). Better still here: don't collect at all — `sum` consumes the
//! iterator directly, saving an allocation (clippy: `needless_collect`).

pub fn sum_valid(input: &str) -> i64 {
    input
        .split(',')
        .filter_map(|s| s.trim().parse::<i64>().ok())
        .sum()
}

#[cfg(test)]
mod tests {
    #[test]
    fn sums_only_valid() {
        assert_eq!(super::sum_valid("1, x, 2,3"), 6);
    }
}
