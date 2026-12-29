//! # ex03 — Counting with macros: recursion, internal rules and the recursion limit
//!
//! **Difficulty:** ★★
//!
//! **Goal:** write four macros. All must expand to a `usize` expression that is a **constant
//! expression** (usable in `const N: usize = ...;` and array lengths):
//!
//! * `count_tts!(...)` — counts *token trees*, recursively: peel one `tt`, add 1, recurse.
//!   `count_tts!(a b c) == 3`, `count_tts!(a, b) == 3` (the comma is a token tree too!),
//!   `count_tts!((a b) [c]) == 2` (a delimited group is ONE token tree).
//! * `count_exprs!(...)` — counts comma-separated *expressions*, recursively:
//!   `count_exprs!(1 + 2, f(x), y) == 3`, trailing comma allowed.
//! * `count_fast!(...)` — counts token trees **without recursion** so it works for 1000 tokens,
//!   where `count_tts!` hits the default recursion limit (128).
//! * `max_of!(a, b, ...)` — the maximum of one or more expressions, recursively, using
//!   `core::cmp::max`. `max_of!(x) == x`. Zero arguments must be a compile error (no arm matches).
//!
//! **Concepts:** recursive macros, base case first, `tt` fragment, internal rules (`@unit`),
//! `recursion_limit`, const-evaluable expansions.
//!
//! **Hints (progressive):**
//! 1. `count_tts!`: arms `() => { 0usize }` and `($head:tt $($tail:tt)*) => { 1usize + count_tts!($($tail)*) }`.
//! 2. `count_exprs!`: `($head:expr $(, $tail:expr)* $(,)?)`. The base case is `()`.
//! 3. `count_fast!`: map every token to `()` with an internal rule `(@unit $t:tt) => { () }`, put
//!    them in an array and ask for its length: `<[()]>::len(&[$(count_fast!(@unit $t)),*])`.
//!    `<[T]>::len` is a `const fn`. The internal rule must come **before** the catch-all arm, or
//!    `@unit x` would be matched (and counted) as two plain tokens.
//! 4. `max_of!`: base `($x:expr) => { $x }`, recursive `($x:expr, $($rest:expr),+) => { ::core::cmp::max($x, max_of!($($rest),+)) }`.
//!    Note: `cmp::max` is not a `const fn`, so `max_of!` only needs to work at runtime.
//!
//! **Run:** `cargo test -p m12-exercises ex03`

macro_rules! count_tts {
    () => { 0usize };
    // Each step peels ONE token tree. Expansion depth = number of tokens, which is why this
    // version hits the recursion limit (default 128) on long inputs.
    ($head:tt $($tail:tt)*) => { 1usize + count_tts!($($tail)*) };
}

macro_rules! count_exprs {
    () => { 0usize };
    // `$(,)?` lets `count_exprs!(a, b,)` work. `expr` fragments may be followed by `,`.
    ($head:expr $(, $tail:expr)* $(,)?) => { 1usize + count_exprs!($($tail),*) };
}

macro_rules! count_fast {
    // Internal rule: by convention internal arms start with `@name` so no user input matches them
    // by accident. It MUST be first: the catch-all below would also match `@unit x`.
    (@unit $t:tt) => { () };
    // No recursion depth: one expansion level, then one level per `@unit` (all siblings).
    ($($t:tt)*) => { <[()]>::len(&[$(count_fast!(@unit $t)),*]) };
}

macro_rules! max_of {
    ($x:expr $(,)?) => { $x };
    ($x:expr, $($rest:expr),+ $(,)?) => { ::core::cmp::max($x, max_of!($($rest),+)) };
}

// Proof that the counting macros are constant expressions (the exercise version may not compile
// these until the macros are implemented, which is why they live outside the tests).
pub const THREE_TTS: usize = count_tts!(a b c);
pub const TWO_EXPRS: usize = count_exprs!(1 + 1, "x");
pub const BUF: [u8; count_fast!(a b c d)] = [0; 4];

// Alternative approaches: the "tt bisection" trick counts in O(log n) depth by splitting the
// input in halves with patterns like `($($a:tt $b:tt)*)`. The `<[()]>::len` trick is simpler
// and equally const; prefer it.

#[cfg(test)]
mod tests {
    #[test]
    fn count_tts_basic() {
        let zero: usize = count_tts!();
        let three: usize = count_tts!(a b c);
        assert_eq!(zero, 0);
        assert_eq!(three, 3);
    }

    #[test]
    fn commas_and_groups_are_token_trees() {
        let with_comma: usize = count_tts!(a, b);
        let groups: usize = count_tts!((a b) [c] {d e f});
        let lit: usize = count_tts!("hello world" 42 'x');
        assert_eq!(with_comma, 3);
        assert_eq!(groups, 3);
        assert_eq!(lit, 3);
    }

    #[test]
    fn count_exprs_basic() {
        let x = 5;
        let n: usize = count_exprs!(1 + 2, x * x, "s", vec![1, 2, 3]);
        assert_eq!(n, 4);
        let trailing: usize = count_exprs!(1, 2,);
        assert_eq!(trailing, 2);
        let none: usize = count_exprs!();
        assert_eq!(none, 0);
    }

    #[test]
    fn count_exprs_does_not_evaluate() {
        let mut hits = 0;
        let n: usize = count_exprs!(
            {
                hits += 1;
                hits
            },
            hits
        );
        assert_eq!(n, 2);
        assert_eq!(hits, 0, "counting must not run the expressions");
    }

    #[test]
    fn count_fast_handles_long_input() {
        // 200 tokens: count_tts! would exceed the recursion limit here.
        let n: usize = count_fast!(
            x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x
            x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x
            x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x
            x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x
            x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x
        );
        assert_eq!(n, 200);
        let zero: usize = count_fast!();
        assert_eq!(zero, 0);
    }

    #[test]
    fn count_fast_does_not_confuse_user_tokens() {
        let n: usize = count_fast!(unit @ x);
        assert_eq!(n, 3);
    }

    #[test]
    fn max_of_variadic() {
        let a: i32 = max_of!(7);
        let b: i32 = max_of!(3, 9, 2);
        let c: i32 = max_of!(-1, -5, -3,);
        assert_eq!((a, b, c), (7, 9, -1));
        let s: &str = max_of!("pear", "apple", "zucchini", "kiwi");
        assert_eq!(s, "zucchini");
    }

    #[test]
    fn constants_from_macros() {
        assert_eq!(super::THREE_TTS, 3);
        assert_eq!(super::TWO_EXPRS, 2);
        assert_eq!(super::BUF.len(), 4);
    }
}
