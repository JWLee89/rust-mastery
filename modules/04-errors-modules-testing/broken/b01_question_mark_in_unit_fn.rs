// Make it compile: `?` can only be used in a function whose return type
// can absorb the residual (Result, Option, or another `FromResidual` type).
//
// Run: rustc --edition 2024 --crate-type lib broken/b01_question_mark_in_unit_fn.rs
// Expected error: E0277 "the `?` operator can only be used in a function that returns `Result` or `Option`"
// Fix it WITHOUT using unwrap/expect: change the signature so the caller decides.

pub fn sum_numbers(text: &str) {
    let mut total = 0i64;
    for line in text.lines() {
        let n: i64 = line.trim().parse()?;
        total += n;
    }
    println!("{total}");
}
