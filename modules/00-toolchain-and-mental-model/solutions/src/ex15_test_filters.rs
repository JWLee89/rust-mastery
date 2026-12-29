//! Solution: ex15 — Collatz, and driving `cargo test` filters.
//!
//! Alternative approaches: memoize step counts in a `Vec<u32>` cache for
//! `longest_under` (dynamic programming) — a big speedup for large limits,
//! at the cost of memory. Module 13 covers measuring such trade-offs.

/// Number of Collatz steps to reach 1 (`None` for 0, which never reaches 1).
pub fn collatz_steps(mut n: u64) -> Option<u32> {
    if n == 0 {
        return None;
    }
    let mut steps = 0;
    while n != 1 {
        // `is_multiple_of` (stable since 1.87) reads better than `n % 2 == 0`
        // (clippy::manual_is_multiple_of nudges you toward it).
        n = if n.is_multiple_of(2) {
            n / 2
        } else {
            3 * n + 1
        };
        steps += 1;
    }
    Some(steps)
}

/// The `n` in `1..limit` with the most steps (smallest such `n` on ties), and its step count.
/// Returns `None` if the range is empty.
pub fn longest_under(limit: u64) -> Option<(u64, u32)> {
    let mut best: Option<(u64, u32)> = None;
    for n in 1..limit {
        // n >= 1 here, so this `?` never actually returns early; it avoids an unwrap.
        let steps = collatz_steps(n)?;
        // Strictly greater keeps the smallest n on ties.
        if best.is_none_or(|(_, s)| steps > s) {
            best = Some((n, steps));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    mod basics {
        use super::*;

        #[test]
        fn one_takes_zero_steps() {
            assert_eq!(collatz_steps(1), Some(0));
        }

        #[test]
        fn small_numbers() {
            assert_eq!(collatz_steps(2), Some(1));
            assert_eq!(collatz_steps(3), Some(7));
            assert_eq!(collatz_steps(6), Some(8));
            assert_eq!(collatz_steps(27), Some(111));
        }

        #[test]
        fn longest_under_ten() {
            assert_eq!(longest_under(10), Some((9, 19)));
        }
    }

    mod edge_cases {
        use super::*;

        #[test]
        fn zero_is_none() {
            assert_eq!(collatz_steps(0), None);
        }

        #[test]
        fn empty_ranges() {
            assert_eq!(longest_under(0), None);
            assert_eq!(longest_under(1), None);
            assert_eq!(longest_under(2), Some((1, 0)));
        }

        #[test]
        fn power_of_two_halves_straight_down() {
            assert_eq!(collatz_steps(1 << 40), Some(40));
        }
    }

    mod slow {
        use super::*;

        #[test]
        #[ignore = "slow in debug builds; run with -- --ignored (try --release too)"]
        fn longest_under_one_million() {
            assert_eq!(longest_under(1_000_000), Some((837_799, 524)));
        }
    }
}
