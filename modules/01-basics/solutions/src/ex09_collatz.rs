//! # Exercise 09 — Collatz sequences with checked arithmetic (★★)
//!
//! **Goal:** implement a loop whose termination nobody can prove (!) and whose intermediate
//! values can exceed the input by orders of magnitude, so overflow must be handled.
//!
//! Collatz step: if n is even, n / 2; if odd, 3n + 1. The conjecture says every n ≥ 1 reaches 1.
//!
//! **Concepts:** `loop` with `break value`, `checked_mul`/`checked_add`, `Option` early exit
//! with `?`, tuples as return values, nested loops with a running maximum.
//!
//! **Hints (progressive):**
//! 1. `n % 2 == 0` on unsigned types: clippy prefers `n.is_multiple_of(2)` (stable since 1.87).
//! 2. `3 * n + 1` must be `n.checked_mul(3)?.checked_add(1)?`.
//! 3. For `longest_below`, track `(best_start, best_steps)` and only replace on a *strictly*
//!    longer chain so ties keep the smaller start.
//!
//! **Run:** `cargo test -p m01-exercises ex09`

/// One Collatz step, `None` on overflow.
pub fn step(n: u64) -> Option<u64> {
    if n.is_multiple_of(2) {
        Some(n / 2)
    } else {
        n.checked_mul(3)?.checked_add(1)
    }
}

/// Number of steps for `n` to reach 1. `steps(1) == Some(0)`, `steps(6) == Some(8)`.
/// `None` for `n == 0` (never reaches 1) or if an intermediate value overflows `u64`.
pub fn steps(n: u64) -> Option<u32> {
    if n == 0 {
        return None;
    }
    let mut n = n; // shadow the parameter as a mutable local
    let mut count = 0;
    while n != 1 {
        n = step(n)?;
        count += 1;
    }
    Some(count)
}

/// Highest value reached on the way from `n` to 1 (including `n` itself), `None` as above.
pub fn peak(n: u64) -> Option<u64> {
    if n == 0 {
        return None;
    }
    let mut cur = n;
    let mut highest = n;
    // `loop` + `break value` makes the result the value of the loop expression.
    let result = loop {
        if cur == 1 {
            break highest;
        }
        cur = step(cur)?;
        highest = highest.max(cur);
    };
    Some(result)
}

/// Among starting values `1..limit`, return `(start, steps)` with the most steps.
/// Ties go to the smaller start. `limit <= 1` gives `None`.
pub fn longest_below(limit: u64) -> Option<(u64, u32)> {
    let mut best: Option<(u64, u32)> = None;
    for start in 1..limit {
        let s = steps(start)?;
        // Destructure the Option-of-tuple with `match`; the `if s <= best_steps` part is a
        // match guard (module 03). Keeping on ties means the smaller start wins.
        match best {
            Some((_, best_steps)) if s <= best_steps => {}
            _ => best = Some((start, s)),
        }
    }
    best
    // Perf note: memoizing step counts in a Vec<u32> (module 05) speeds this up ~10x for
    // limit = 1_000_000. Measure it yourself with `cargo test --release` and `Instant::now()`.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex09_step() {
        assert_eq!(step(6), Some(3));
        assert_eq!(step(3), Some(10));
        assert_eq!(step(1), Some(4));
        assert_eq!(step(u64::MAX), None, "3n+1 overflows");
        assert_eq!(step(u64::MAX - 1), Some(u64::MAX / 2));
    }

    #[test]
    fn ex09_steps_small() {
        assert_eq!(steps(0), None);
        assert_eq!(steps(1), Some(0));
        assert_eq!(steps(2), Some(1));
        assert_eq!(steps(6), Some(8));
        assert_eq!(steps(7), Some(16));
        assert_eq!(steps(27), Some(111));
    }

    #[test]
    fn ex09_steps_overflow_is_none_not_panic() {
        // Odd and huge: the very first 3n+1 overflows.
        assert_eq!(steps(u64::MAX), None);
    }

    #[test]
    fn ex09_peak() {
        assert_eq!(peak(0), None);
        assert_eq!(peak(1), Some(1));
        assert_eq!(peak(6), Some(16));
        assert_eq!(peak(27), Some(9232));
        assert_eq!(peak(16), Some(16), "start counts as visited");
    }

    #[test]
    fn ex09_longest_below() {
        assert_eq!(longest_below(0), None);
        assert_eq!(longest_below(1), None);
        assert_eq!(longest_below(2), Some((1, 0)));
        assert_eq!(longest_below(10), Some((9, 19)));
        assert_eq!(longest_below(100), Some((97, 118)));
        assert_eq!(longest_below(10_000), Some((6171, 261)));
    }
}
