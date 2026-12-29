//! # Exercise 10 — Primes: trial division and the Sieve of Eratosthenes (★★)
//!
//! **Goal:** write the two classic prime algorithms, using a fixed-size stack array for the
//! sieve, and understand why the sieve is O(n log log n) while trial division is O(√n) per query.
//!
//! **Concepts:** `isqrt`, `while i * i <= n`, arrays `[bool; N]` with const generics,
//! `step_by`, ranges `a..b` / `a..=b`, indexing with `usize`, `Vec` as a growable list (preview).
//!
//! **Hints (progressive):**
//! 1. Trial division only needs to test divisors up to √n, and only odd ones after 2.
//! 2. Sieve: start with all `true`, mark 0 and 1 `false`; for each `p` with `p*p < N` that is
//!    still `true`, mark `p*p, p*p+p, ...` as `false`. Why start at `p*p`?
//! 3. `nth_prime` doesn't know an upper bound in advance: grow a `Vec<u64>` of found primes and
//!    test new candidates only against primes ≤ √candidate.
//!
//! **Run:** `cargo test -p m01-exercises ex10`

/// Deterministic primality by trial division.
pub fn is_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    if n < 4 {
        return true; // 2 and 3
    }
    if n.is_multiple_of(2) {
        return false;
    }
    // `isqrt` (stable since 1.84) avoids both float rounding issues of `(n as f64).sqrt()` and
    // the overflow risk of `i * i <= n` when n is near u64::MAX.
    let limit = n.isqrt();
    let mut d = 3;
    while d <= limit {
        if n.is_multiple_of(d) {
            return false;
        }
        d += 2;
    }
    true
}

/// Sieve of Eratosthenes: `flags[i]` is true iff `i` is prime, for `i < N`.
pub fn sieve<const N: usize>() -> [bool; N] {
    // Arrays live on the stack: fine for small N. For N in the millions, a heap Vec<bool>
    // (or a bitset) avoids blowing the default 8 MiB main-thread / 2 MiB spawned-thread stack.
    let mut flags = [true; N];
    for f in flags.iter_mut().take(2) {
        *f = false; // 0 and 1 (handles N < 2 without indexing out of bounds)
    }
    let mut p = 2;
    while p * p < N {
        if flags[p] {
            // Every composite below p*p has a smaller prime factor and was already crossed out.
            for multiple in (p * p..N).step_by(p) {
                flags[multiple] = false;
            }
        }
        p += 1;
    }
    flags
}

/// Number of primes strictly below `N`, using `sieve`.
pub fn count_primes_below<const N: usize>() -> usize {
    let flags = sieve::<N>(); // "turbofish" supplies the const generic explicitly
    let mut count = 0;
    for is_p in flags {
        if is_p {
            count += 1;
        }
    }
    count
}

/// The n-th prime, 1-indexed: `nth_prime(1) == 2`, `nth_prime(6) == 13`.
/// Panics with a message containing `"1-indexed"` if `n == 0` (use `assert!`).
pub fn nth_prime(n: usize) -> u64 {
    assert!(n > 0, "primes are 1-indexed");
    let mut primes: Vec<u64> = Vec::with_capacity(n); // one allocation up front
    let mut candidate = 2;
    while primes.len() < n {
        let mut prime = true;
        for &p in &primes {
            if p * p > candidate {
                break; // no divisor ≤ √candidate: it's prime
            }
            if candidate.is_multiple_of(p) {
                prime = false;
                break;
            }
        }
        if prime {
            primes.push(candidate);
        }
        candidate += if candidate == 2 { 1 } else { 2 }; // `if` as an expression, inline
    }
    primes[n - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ex10_is_prime_small() {
        let expected = [
            false, false, true, true, false, true, false, true, false, false, false, true, false,
            true, false, false, false, true, false, true,
        ];
        for (n, &want) in expected.iter().enumerate() {
            assert_eq!(is_prime(n as u64), want, "n = {n}");
        }
    }

    #[test]
    fn ex10_is_prime_large() {
        assert!(is_prime(1_000_000_007));
        assert!(!is_prime(1_000_000_007 * 3));
        assert!(is_prime(4_294_967_291), "largest prime below 2^32");
        assert!(!is_prime(4_294_967_297), "2^32 + 1 = 641 * 6700417");
        assert!(!is_prime(u64::MAX), "divisible by 3");
    }

    #[test]
    fn ex10_sieve_matches_trial_division() {
        let flags = sieve::<1000>();
        for (i, &f) in flags.iter().enumerate() {
            assert_eq!(f, is_prime(i as u64), "i = {i}");
        }
    }

    #[test]
    fn ex10_sieve_tiny_sizes() {
        assert_eq!(sieve::<0>(), []);
        assert_eq!(sieve::<1>(), [false]);
        assert_eq!(sieve::<2>(), [false, false]);
        assert_eq!(sieve::<3>(), [false, false, true]);
        assert_eq!(sieve::<5>(), [false, false, true, true, false]);
    }

    #[test]
    fn ex10_count_primes_below() {
        assert_eq!(count_primes_below::<10>(), 4);
        assert_eq!(count_primes_below::<100>(), 25);
        assert_eq!(count_primes_below::<10_000>(), 1229);
    }

    #[test]
    fn ex10_nth_prime() {
        assert_eq!(nth_prime(1), 2);
        assert_eq!(nth_prime(2), 3);
        assert_eq!(nth_prime(6), 13);
        assert_eq!(nth_prime(1000), 7919);
        assert_eq!(nth_prime(10_001), 104_743);
    }

    #[test]
    #[should_panic(expected = "1-indexed")]
    fn ex10_nth_prime_zero_panics() {
        nth_prime(0);
    }
}
