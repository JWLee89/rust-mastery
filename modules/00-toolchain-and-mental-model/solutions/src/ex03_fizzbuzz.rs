//! Solution: ex03 — FizzBuzz, the Rust way.
//!
//! Alternative approaches: an `if / else if` chain checking `n % 15` first works,
//! but `match` on a tuple makes the four cases visibly exhaustive — the compiler
//! proves you covered everything. Returning `Cow<'static, str>` would avoid
//! allocating for "Fizz"/"Buzz" (module 14 territory).

/// 3 -> "Fizz", 5 -> "Buzz", 15 -> "FizzBuzz", otherwise the number.
pub fn fizzbuzz(n: u32) -> String {
    // Matching on a tuple of remainders: the `_` arms are checked top to bottom,
    // and the final `_` makes the match exhaustive.
    match (n % 3, n % 5) {
        (0, 0) => "FizzBuzz".to_string(),
        (0, _) => "Fizz".to_string(),
        (_, 0) => "Buzz".to_string(),
        _ => n.to_string(),
    }
}

/// fizzbuzz(1..=n)
pub fn fizzbuzz_seq(n: u32) -> Vec<String> {
    // `1..=n` is an inclusive range; for n == 0 it is empty, so no special case.
    (1..=n).map(fizzbuzz).collect()
}

/// Counts of ("Fizz", "Buzz", "FizzBuzz") in 1..=n.
pub fn fizzbuzz_counts(n: u32) -> (usize, usize, usize) {
    // Arithmetic beats generating strings: no allocation, O(1).
    // Multiples of 15 are counted in both n/3 and n/5, so subtract them out.
    let n = n as usize;
    let both = n / 15;
    (n / 3 - both, n / 5 - both, both)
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
