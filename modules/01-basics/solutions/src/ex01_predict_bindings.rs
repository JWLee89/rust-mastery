//! # Exercise 01 — Predict the output: bindings, shadowing, blocks (★ warmup)
//!
//! **Goal:** build an accurate mental model of `let`, `mut`, shadowing, block scope and
//! blocks-as-expressions *before* you run anything.
//!
//! Each `snippet_*` function below is a tiny program. Its matching `predict_*` function must
//! return the value you believe the snippet returns. **Do not run the snippet first.** Read it,
//! write your prediction, then run the tests. If you were wrong, write one sentence in a
//! comment explaining *why* — that sentence is the learning.
//!
//! **Concepts:** shadowing vs mutation, block scope, tail expressions, `;` turning an expression
//! into a statement, `const`, integer literal types.
//!
//! **Hints (progressive):**
//! 1. Shadowing creates a *new* binding; the old one still exists until its scope ends.
//! 2. A `{ ... }` block's value is its last expression *without* a trailing semicolon.
//! 3. Shadowing inside an inner block does not affect the outer binding after the block ends.
//!
//! **Run:** `cargo test -p m01-exercises ex01`

// ---------------------------------------------------------------------------
// Snippets (read these, do not edit)
// ---------------------------------------------------------------------------

pub fn snippet_a() -> i32 {
    let x = 5;
    let x = x + 1;
    {
        let x = x * 2;
        let _ = x;
    }
    x
}

pub fn snippet_b() -> i32 {
    let mut total = 0;
    let y = {
        total += 10;
        total * 3
    };
    total + y
}

#[allow(clippy::let_and_return)] // the redundant final binding is part of the puzzle
pub fn snippet_c() -> u32 {
    let spaces = "   ";
    let spaces = spaces.len(); // shadowing may change the *type*
    let spaces = spaces as u32 * 2;
    spaces
}

pub fn snippet_d() -> i32 {
    const BASE: i32 = 100;
    let n = 7;
    let n = {
        let n = n * 2;
        n + BASE
    };
    n - 1
}

pub fn snippet_e() -> i32 {
    let mut a = 1;
    let b = a; // i32 is Copy: b is an independent copy
    a += 41;
    a - b
}

pub fn snippet_f() -> (i32, i32) {
    let mut x = 1;
    let y = {
        x += 1;
        let x = x * 10;
        x + 1
    };
    (x, y)
}

// ---------------------------------------------------------------------------
// Your predictions
// ---------------------------------------------------------------------------

pub fn predict_a() -> i32 {
    // The inner block shadows x only inside the braces; the outer x is still 6.
    6
}

pub fn predict_b() -> i32 {
    // total becomes 10, the block evaluates to 30, so 10 + 30.
    40
}

pub fn predict_c() -> u32 {
    // "   ".len() == 3 (usize), then cast to u32 and doubled.
    6
}

pub fn predict_d() -> i32 {
    // inner n = 14, block = 114, then 114 - 1.
    113
}

pub fn predict_e() -> i32 {
    // b copied the old value 1; a became 42.
    41
}

pub fn predict_f() -> (i32, i32) {
    // `x += 1` mutates the OUTER x (now 2). `let x = x * 10` shadows only inside the block.
    (2, 21)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex01_snippet_a() {
        assert_eq!(predict_a(), snippet_a());
    }

    #[test]
    fn ex01_snippet_b() {
        assert_eq!(predict_b(), snippet_b());
    }

    #[test]
    fn ex01_snippet_c() {
        assert_eq!(predict_c(), snippet_c());
    }

    #[test]
    fn ex01_snippet_d() {
        assert_eq!(predict_d(), snippet_d());
    }

    #[test]
    fn ex01_snippet_e() {
        assert_eq!(predict_e(), snippet_e());
    }

    #[test]
    fn ex01_snippet_f() {
        assert_eq!(predict_f(), snippet_f());
    }
}
