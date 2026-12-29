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
    todo!()
}

/// Classify an age with a `match` on ranges:
/// 0..=12 "child", 13..=19 "teen", 20..=64 "adult", 65 and above "senior".
pub fn life_stage(age: u8) -> &'static str {
    todo!()
}

/// Classic FizzBuzz for a single number, written as a `match` on a tuple.
/// Multiples of 15 -> "FizzBuzz", of 3 -> "Fizz", of 5 -> "Buzz", otherwise the number.
pub fn fizzbuzz(n: u32) -> String {
    todo!()
}

/// Return the smallest perfect square strictly greater than `n`, using `loop` with
/// `break value`. Example: `first_square_above(10) == 16`, `first_square_above(16) == 25`.
pub fn first_square_above(n: u64) -> u64 {
    todo!()
}

/// Find the first (row, col) in row-major order where `grid[row][col] == target`.
/// Use a labeled loop or labeled block. Return `None` if absent.
pub fn find_in_grid(grid: &[[i32; 4]; 3], target: i32) -> Option<(usize, usize)> {
    todo!()
}

/// Count how many iterations the "subtract the largest digit" game takes to reach 0.
/// Each step: n = n - (largest decimal digit of n). Example: 24 -> 20 -> 18 -> 10 -> 9 -> 0
/// is 5 steps. Use `while` for the outer loop.
pub fn largest_digit_steps(mut n: u32) -> u32 {
    todo!()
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
