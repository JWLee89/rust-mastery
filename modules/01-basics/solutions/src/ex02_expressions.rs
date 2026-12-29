//! # Exercise 02 — Everything is an expression (★ warmup)
//!
//! **Goal:** write control flow the Rust way: `if` and `match` *produce values*, `loop` can
//! `break` with a value, and labeled breaks/blocks let you exit nested structures cleanly.
//! Avoid `let mut result; ... result = ...;` patterns — bind the value of the expression.
//!
//! **Concepts:** `if` as expression, `match` on integer ranges and tuples, `loop` + `break value`,
//! labeled `'outer:` loops, labeled blocks, `return` vs tail expression.
//!
//! **Hints (progressive):**
//! 1. `let s = if x < 0 { -1 } else if x == 0 { 0 } else { 1 };`
//! 2. Range patterns: `0..=12 => ...`, `13..=19 => ...`, `_ => ...`. Match on a tuple with
//!    `match (a % 3, a % 5) { (0, 0) => ..., ... }`.
//! 3. For the nested search, put a label on the outer `for` and `break 'outer` — or write the
//!    whole search as a labeled block `'found: { ... }` that evaluates to an `Option`.
//!
//! **Run:** `cargo test -p m01-exercises ex02`

/// Returns -1, 0 or 1 according to the sign of `x`.
/// Use an `if`/`else if`/`else` *expression* (no `return`, no `mut`).
pub fn sign(x: i64) -> i64 {
    // Idiom note: `x.signum()` exists and is what you'd use in production. Here we practice
    // `if` as an expression: every branch yields an i64, and the whole `if` is the tail.
    if x < 0 {
        -1
    } else if x == 0 {
        0
    } else {
        1
    }
}

/// Classify an age with a `match` on ranges:
/// 0..=12 "child", 13..=19 "teen", 20..=64 "adult", 65 and above "senior".
pub fn life_stage(age: u8) -> &'static str {
    // `match` must be exhaustive. For u8 the ranges below cover 0..=255 exactly, so no `_`
    // arm is needed — the compiler checks integer range coverage for you (E0004 otherwise).
    match age {
        0..=12 => "child",
        13..=19 => "teen",
        20..=64 => "adult",
        65..=u8::MAX => "senior",
    }
}

/// Classic FizzBuzz for a single number, written as a `match` on a tuple.
/// Multiples of 15 -> "FizzBuzz", of 3 -> "Fizz", of 5 -> "Buzz", otherwise the number.
pub fn fizzbuzz(n: u32) -> String {
    // Matching on a tuple of remainders makes the four cases explicit and order-independent
    // except for the first-match-wins rule, which we rely on for (0, 0).
    match (n % 3, n % 5) {
        (0, 0) => "FizzBuzz".to_string(),
        (0, _) => "Fizz".to_string(),
        (_, 0) => "Buzz".to_string(),
        _ => n.to_string(),
    }
}

/// Return the smallest perfect square strictly greater than `n`, using `loop` with
/// `break value`. Example: `first_square_above(10) == 16`, `first_square_above(16) == 25`.
pub fn first_square_above(n: u64) -> u64 {
    let mut k: u64 = 0;
    // `loop` is the only loop that can `break` with a value, because it is the only loop the
    // compiler knows runs until a `break` (its type is the type of the break values).
    loop {
        let sq = k * k;
        if sq > n {
            break sq;
        }
        k += 1;
    }
    // Alternative: `let r = n.isqrt() + 1; r * r` — O(1), and what you'd ship.
}

/// Find the first (row, col) in row-major order where `grid[row][col] == target`.
/// Use a labeled loop or labeled block. Return `None` if absent.
pub fn find_in_grid(grid: &[[i32; 4]; 3], target: i32) -> Option<(usize, usize)> {
    // A labeled block is an expression: it evaluates to whatever we `break` out of it with,
    // or to its tail expression if we fall through. This replaces the C idiom of a `found`
    // flag plus `goto`/double `break`.
    'search: {
        for (r, row) in grid.iter().enumerate() {
            for (c, &value) in row.iter().enumerate() {
                if value == target {
                    break 'search Some((r, c));
                }
            }
        }
        None
    }
}

/// Count how many iterations the "subtract the largest digit" game takes to reach 0.
/// Each step: n = n - (largest decimal digit of n). Example: 24 -> 20 -> 18 -> 10 -> 9 -> 0
/// is 5 steps. Use `while` for the outer loop.
pub fn largest_digit_steps(mut n: u32) -> u32 {
    let mut steps = 0;
    while n > 0 {
        // Inner computation is a block expression: it yields the largest digit.
        let largest = {
            let mut m = n;
            let mut best = 0;
            while m > 0 {
                best = best.max(m % 10);
                m /= 10;
            }
            best
        };
        n -= largest;
        steps += 1;
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex02_sign_negative_zero_positive() {
        assert_eq!(sign(-42), -1);
        assert_eq!(sign(0), 0);
        assert_eq!(sign(7), 1);
        assert_eq!(sign(i64::MIN), -1);
        assert_eq!(sign(i64::MAX), 1);
    }

    #[test]
    fn ex02_life_stage_boundaries() {
        assert_eq!(life_stage(0), "child");
        assert_eq!(life_stage(12), "child");
        assert_eq!(life_stage(13), "teen");
        assert_eq!(life_stage(19), "teen");
        assert_eq!(life_stage(20), "adult");
        assert_eq!(life_stage(64), "adult");
        assert_eq!(life_stage(65), "senior");
        assert_eq!(life_stage(255), "senior");
    }

    #[test]
    fn ex02_fizzbuzz_cases() {
        assert_eq!(fizzbuzz(1), "1");
        assert_eq!(fizzbuzz(3), "Fizz");
        assert_eq!(fizzbuzz(5), "Buzz");
        assert_eq!(fizzbuzz(15), "FizzBuzz");
        assert_eq!(fizzbuzz(0), "FizzBuzz");
        assert_eq!(fizzbuzz(98), "98");
    }

    #[test]
    fn ex02_first_square_above() {
        assert_eq!(first_square_above(0), 1);
        assert_eq!(first_square_above(1), 4);
        assert_eq!(first_square_above(10), 16);
        assert_eq!(first_square_above(16), 25);
        assert_eq!(first_square_above(1_000_000), 1_002_001);
    }

    #[test]
    fn ex02_find_in_grid() {
        let g = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 6, 11, 12]];
        assert_eq!(find_in_grid(&g, 1), Some((0, 0)));
        assert_eq!(
            find_in_grid(&g, 6),
            Some((1, 1)),
            "first match in row-major order"
        );
        assert_eq!(find_in_grid(&g, 12), Some((2, 3)));
        assert_eq!(find_in_grid(&g, 99), None);
    }

    #[test]
    fn ex02_largest_digit_steps() {
        assert_eq!(largest_digit_steps(0), 0);
        assert_eq!(largest_digit_steps(9), 1);
        assert_eq!(largest_digit_steps(10), 2); // 10 -> 9 -> 0
        assert_eq!(largest_digit_steps(24), 5);
    }
}
