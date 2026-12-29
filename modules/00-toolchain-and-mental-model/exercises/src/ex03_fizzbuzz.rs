//! # ex03 — FizzBuzz, the Rust way  (★ warmup)
//!
//! **Goal:** the classic, but idiomatic: `match` on a tuple, ranges, and a
//! closed-form count that does not allocate.
//!
//! **Concepts:** `match` with tuple patterns, `%`, `to_string`, `1..=n`,
//! `map(...).collect()`, thinking about cost.
//!
//! **Hints:**
//! 1. `match (n % 3, n % 5) { (0, 0) => ..., (0, _) => ..., ... }`
//! 2. `(1..=n).map(fizzbuzz).collect()` — a function name can be passed where a closure is expected.
//! 3. For counts: how many multiples of 3 are in `1..=n`? Multiples of 15 are "FizzBuzz",
//!    not "Fizz" — subtract them.
//! 4. The last test uses n = 1e9: generating strings would take far too long/too much memory.
//!
//! **Run:** `cargo test -p m00-exercises ex03`

/// Multiples of 15 -> "FizzBuzz", of 3 -> "Fizz", of 5 -> "Buzz", else the number.
pub fn fizzbuzz(n: u32) -> String {
    todo!()
}

/// `fizzbuzz(i)` for `i` in `1..=n` (empty for 0).
pub fn fizzbuzz_seq(n: u32) -> Vec<String> {
    todo!()
}

/// Returns `(fizz_count, buzz_count, fizzbuzz_count)` over `1..=n`, in O(1).
pub fn fizzbuzz_counts(n: u32) -> (usize, usize, usize) {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_numbers() {
        assert_eq!(fizzbuzz(1), "1");
        assert_eq!(fizzbuzz(2), "2");
        assert_eq!(fizzbuzz(98), "98");
    }

    #[test]
    fn fizz_buzz_fizzbuzz() {
        assert_eq!(fizzbuzz(3), "Fizz");
        assert_eq!(fizzbuzz(5), "Buzz");
        assert_eq!(fizzbuzz(15), "FizzBuzz");
        assert_eq!(fizzbuzz(30), "FizzBuzz");
        assert_eq!(fizzbuzz(9), "Fizz");
        assert_eq!(fizzbuzz(10), "Buzz");
    }

    #[test]
    fn zero_is_divisible_by_everything() {
        assert_eq!(fizzbuzz(0), "FizzBuzz");
    }

    #[test]
    fn seq_first_fifteen() {
        let expected = [
            "1", "2", "Fizz", "4", "Buzz", "Fizz", "7", "8", "Fizz", "Buzz", "11", "Fizz", "13",
            "14", "FizzBuzz",
        ];
        assert_eq!(fizzbuzz_seq(15), expected);
    }

    #[test]
    fn seq_empty_for_zero() {
        assert!(fizzbuzz_seq(0).is_empty());
    }

    #[test]
    fn counts_match_brute_force() {
        for n in [0, 1, 14, 15, 16, 100, 1000] {
            let seq = fizzbuzz_seq(n);
            let count = |s: &str| seq.iter().filter(|x| x.as_str() == s).count();
            assert_eq!(
                fizzbuzz_counts(n),
                (count("Fizz"), count("Buzz"), count("FizzBuzz")),
                "n = {n}"
            );
        }
    }

    #[test]
    fn counts_large_n_is_fast() {
        // Should not allocate a billion strings.
        assert_eq!(
            fizzbuzz_counts(1_000_000_000),
            (266_666_667, 133_333_334, 66_666_666)
        );
    }
}
