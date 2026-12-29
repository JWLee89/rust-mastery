// FIXED: return `Result` and let the caller decide what to do with a failure.
// `?` desugars to an early `return Err(From::from(e))`, which needs a function
// whose return type can hold that `Err` — `()` can't.
//
// Bonus fixes: a library function shouldn't print; return the value instead.

use std::num::ParseIntError;

pub fn sum_numbers(text: &str) -> Result<i64, ParseIntError> {
    let mut total = 0i64;
    for line in text.lines() {
        let n: i64 = line.trim().parse()?;
        total += n;
    }
    Ok(total)
}

// Iterator version (Module 05 preview): `Result: Sum` short-circuits.
pub fn sum_numbers_iter(text: &str) -> Result<i64, ParseIntError> {
    text.lines().map(|l| l.trim().parse::<i64>()).sum()
}
