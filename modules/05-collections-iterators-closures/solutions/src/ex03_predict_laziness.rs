//! # ex03 — Predict the output: laziness and adapter semantics
//!
//! **Difficulty:** ★★
//!
//! **Goal:** build an accurate mental model of *when* iterator closures run and *what* each
//! adapter yields. Each `answer_*` function returns your prediction; the matching test runs the
//! real code and compares. **Do not run the code first** — write down your answer, then test.
//!
//! **Concepts:** laziness (nothing happens until a consumer pulls), short-circuiting
//! (`take`, `any`, `find`, `nth`), `zip` stops at the shorter side, `scan`, `skip_while` vs
//! `filter`, `step_by`, `chain`, `rev`, `max_by_key` tie-breaking, `fold`.
//!
//! **Hints:**
//! 1. Iterators are *pull-based*: the consumer calls `next()` on the last adapter, which calls
//!    `next()` on the one before it, and so on. One element flows through the whole chain at a
//!    time.
//! 2. An adapter that is never consumed never runs its closure.
//! 3. `max_by_key` returns the **last** maximum on ties; `min_by_key` returns the **first**
//!    minimum.
//!
//! **Run:** `cargo test -p m05-exercises ex03`

/// Q1: how many times does the `map` closure run in
/// `(1..=10).map(|x| { calls += 1; x * 2 }).take(3).count()`?
pub fn answer_q1_calls_with_take() -> u32 {
    3 // take(3) stops pulling after 3 items; the map closure never sees 4..=10
}

/// Q2: how many times does the closure run in
/// `let _ = v.iter().map(|x| { calls += 1; x });` (never consumed)?
pub fn answer_q2_unconsumed() -> u32 {
    0 // adapters are lazy: building the chain runs nothing
}

/// Q3: `(1..).filter(|x| x % 3 == 0).nth(2)`
pub fn answer_q3_nth() -> Option<u32> {
    Some(9) // 3, 6, 9 -> index 2 is 9. Works on an infinite range because nth stops early.
}

/// Q4: the interleaving log for
/// `[1, 2, 3].iter().map(|x| log "m{x}").filter(|x| log "f{x}"; keep odd).collect()`
/// Give the log as a Vec of strings, e.g. `["m1", ...]`.
pub fn answer_q4_order() -> Vec<&'static str> {
    // One element travels through the whole chain before the next is pulled.
    vec!["m1", "f1", "m2", "f2", "m3", "f3"]
}

/// Q5: `[1, 2, 3, 4].iter().zip("ab".chars()).count()`
pub fn answer_q5_zip_len() -> usize {
    2 // zip ends when either side ends
}

/// Q6: `[1, 2, 3, 4].iter().scan(0, |acc, &x| { *acc += x; Some(*acc) }).collect::<Vec<_>>()`
pub fn answer_q6_scan() -> Vec<i32> {
    vec![1, 3, 6, 10] // running sum: scan carries mutable state and yields per step
}

/// Q7: `[1, 5, 2, 7, 3].iter().skip_while(|&&x| x < 5).collect::<Vec<_>>()` vs the same with
/// `filter(|&&x| x >= 5)`. Return `(skip_while_result, filter_result)`.
pub fn answer_q7_skip_while_vs_filter() -> (Vec<i32>, Vec<i32>) {
    // skip_while drops only the *prefix* that matches; once it sees 5 it yields everything.
    (vec![5, 2, 7, 3], vec![5, 7])
}

/// Q8: `(0..10).step_by(3).chain(20..22).rev().collect::<Vec<_>>()`
pub fn answer_q8_step_chain_rev() -> Vec<i32> {
    // step_by(3) on 0..10 -> 0,3,6,9 ; chain -> 0,3,6,9,20,21 ; rev -> 21,20,9,6,3,0.
    // rev works because StepBy<Range> and Chain are DoubleEndedIterators.
    vec![21, 20, 9, 6, 3, 0]
}

/// Q9: `["bb", "a", "cc", "d"].iter().enumerate().max_by_key(|(_, s)| s.len()).map(|(i, _)| i)`
pub fn answer_q9_max_by_key_tie() -> Option<usize> {
    Some(2) // "bb" (0) and "cc" (2) tie on len 2; max_by_key keeps the LAST max
}

/// Q10: `["a", "b", "c"].iter().fold(String::from(">"), |acc, s| format!("{s}{acc}"))`
pub fn answer_q10_fold_order() -> String {
    "cba>".to_string() // fold goes left to right; each step prepends
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q1_calls_with_take() {
        let mut calls = 0;
        let n = (1..=10)
            .map(|x| {
                calls += 1;
                x * 2
            })
            .take(3)
            .count();
        assert_eq!(n, 3);
        assert_eq!(answer_q1_calls_with_take(), calls);
    }

    #[test]
    #[allow(clippy::let_underscore_must_use, clippy::let_underscore_untyped, clippy::manual_inspect)]
    fn q2_unconsumed() {
        let mut calls = 0;
        let v = [1, 2, 3];
        let _ = v.iter().map(|x| {
            calls += 1;
            x
        });
        assert_eq!(answer_q2_unconsumed(), calls);
    }

    #[test]
    fn q3_nth() {
        let actual = (1u32..).filter(|x| x % 3 == 0).nth(2);
        assert_eq!(answer_q3_nth(), actual);
    }

    #[test]
    fn q4_order() {
        // Two closures can't both hold `&mut log` at once (E0499), so the test harness uses a
        // RefCell (shared mutability checked at runtime; taught in module 08).
        let log = std::cell::RefCell::new(Vec::new());
        let _kept: Vec<i32> = [1, 2, 3]
            .iter()
            .map(|&x| {
                log.borrow_mut().push(format!("m{x}"));
                x
            })
            .filter(|&x| {
                log.borrow_mut().push(format!("f{x}"));
                x % 2 == 1
            })
            .collect();
        let actual = log.into_inner();
        assert_eq!(answer_q4_order(), actual);
    }

    #[test]
    fn q5_zip_len() {
        let actual = [1, 2, 3, 4].iter().zip("ab".chars()).count();
        assert_eq!(answer_q5_zip_len(), actual);
    }

    #[test]
    fn q6_scan() {
        let actual: Vec<i32> = [1, 2, 3, 4]
            .iter()
            .scan(0, |acc, &x| {
                *acc += x;
                Some(*acc)
            })
            .collect();
        assert_eq!(answer_q6_scan(), actual);
    }

    #[test]
    fn q7_skip_while_vs_filter() {
        let a: Vec<i32> = [1, 5, 2, 7, 3].iter().copied().skip_while(|&x| x < 5).collect();
        let b: Vec<i32> = [1, 5, 2, 7, 3].iter().copied().filter(|&x| x >= 5).collect();
        assert_eq!(answer_q7_skip_while_vs_filter(), (a, b));
    }

    #[test]
    fn q8_step_chain_rev() {
        let actual: Vec<i32> = (0..10).step_by(3).chain(20..22).rev().collect();
        assert_eq!(answer_q8_step_chain_rev(), actual);
    }

    #[test]
    fn q9_max_by_key_tie() {
        let actual = ["bb", "a", "cc", "d"]
            .iter()
            .enumerate()
            .max_by_key(|(_, s)| s.len())
            .map(|(i, _)| i);
        assert_eq!(answer_q9_max_by_key_tie(), actual);
    }

    #[test]
    fn q10_fold_order() {
        let actual = ["a", "b", "c"]
            .iter()
            .fold(String::from(">"), |acc, s| format!("{s}{acc}"));
        assert_eq!(answer_q10_fold_order(), actual);
    }
}
