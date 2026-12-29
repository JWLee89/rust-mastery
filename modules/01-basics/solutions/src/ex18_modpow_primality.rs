//! # Exercise 18 — Modular exponentiation and deterministic Miller–Rabin (★★★★)
//!
//! **Goal:** a fast, *correct* primality test for every `u64`, the kind used in hash-table
//! sizing, cryptography toy code and competitive programming. Trial division (exercise 10)
//! takes ~2^31 steps for a 64-bit prime; Miller–Rabin takes a few hundred multiplications.
//!
//! **Concepts:** widening multiplication in `u128` to avoid overflow, exponentiation by
//! squaring modulo m, `trailing_zeros` to factor out powers of two, labeled `continue`,
//! arrays of constants, early returns.
//!
//! **Background:** write `n - 1 = d · 2^s` with `d` odd. For a base `a`, `n` passes if
//! `a^d ≡ 1 (mod n)` or `a^(d·2^r) ≡ n-1 (mod n)` for some `0 ≤ r < s`. A composite passes for
//! at most 1/4 of bases; for `n < 2^64`, testing the bases
//! `[2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37]` is proven to be *deterministic*.
//!
//! **Hints (progressive):**
//! 1. `mul_mod(a, b, m) = ((a as u128 * b as u128) % m as u128) as u64` — but write it with
//!    `u128::from` and justify the final narrowing.
//! 2. `pow_mod`: same loop as `pow` in exercise 13, but every multiply is a `mul_mod`, so it
//!    can never overflow.
//! 3. `s = (n - 1).trailing_zeros()`, `d = (n - 1) >> s`.
//! 4. Use `'bases: for &a in &BASES { ... continue 'bases; ... return false; }`.
//!
//! **Run:** `cargo test -p m01-exercises ex18`

/// `(a * b) mod m` without overflow. `m > 0`.
pub fn mul_mod(a: u64, b: u64, m: u64) -> u64 {
    let wide = u128::from(a) * u128::from(b) % u128::from(m);
    // The remainder is < m ≤ u64::MAX, so the narrowing cast is exact.
    // On aarch64/x86_64 the 64×64→128 multiply is a single instruction pair (umulh/mul).
    wide as u64
}

/// `base^exp mod m` by square-and-multiply. `m > 0`; `pow_mod(x, 0, 1) == 0`.
pub fn pow_mod(base: u64, exp: u64, m: u64) -> u64 {
    let mut result = 1 % m; // handles m == 1, where every residue is 0
    let mut base = base % m;
    let mut exp = exp;
    while exp > 0 {
        if exp & 1 == 1 {
            result = mul_mod(result, base, m);
        }
        base = mul_mod(base, base, m);
        exp >>= 1;
    }
    result
}

/// Deterministic Miller–Rabin for all `u64`.
pub fn is_prime(n: u64) -> bool {
    const BASES: [u64; 12] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];

    if n < 2 {
        return false;
    }
    // Small primes (and multiples of them) are handled by trial division against BASES.
    // This also guarantees `a < n` for every base used below.
    for p in BASES {
        if n == p {
            return true;
        }
        if n.is_multiple_of(p) {
            return false;
        }
    }

    let s = (n - 1).trailing_zeros();
    let d = (n - 1) >> s;

    'bases: for a in BASES {
        let mut x = pow_mod(a, d, n);
        if x == 1 || x == n - 1 {
            continue 'bases; // this base is not a witness of compositeness
        }
        for _ in 1..s {
            x = mul_mod(x, x, n);
            if x == n - 1 {
                continue 'bases;
            }
        }
        return false; // `a` is a witness: n is definitely composite
    }
    true
}

/// Smallest prime ≥ `n`, or `None` if there is none in `u64` range.
pub fn next_prime(n: u64) -> Option<u64> {
    let mut c = n.max(2);
    loop {
        if is_prime(c) {
            break Some(c);
        }
        c = c.checked_add(1)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trial_division(n: u64) -> bool {
        if n < 2 {
            return false;
        }
        let mut d = 2;
        while d * d <= n {
            if n.is_multiple_of(d) {
                return false;
            }
            d += 1;
        }
        true
    }

    #[test]
    fn ex18_mul_mod_no_overflow() {
        assert_eq!(mul_mod(3, 4, 5), 2);
        assert_eq!(mul_mod(u64::MAX, u64::MAX, u64::MAX), 0);
        assert_eq!(mul_mod(u64::MAX - 1, u64::MAX - 1, u64::MAX), 1);
        assert_eq!(mul_mod(1 << 63, 2, u64::MAX), 1);
        assert_eq!(mul_mod(12345, 0, 7), 0);
    }

    #[test]
    fn ex18_pow_mod() {
        assert_eq!(pow_mod(2, 10, 1000), 24);
        assert_eq!(pow_mod(3, 0, 7), 1);
        assert_eq!(pow_mod(3, 0, 1), 0);
        assert_eq!(pow_mod(0, 0, 7), 1);
        assert_eq!(pow_mod(5, 117, 19), 1);
        // Fermat: a^(p-1) ≡ 1 mod p for prime p.
        let p = 1_000_000_007;
        assert_eq!(pow_mod(123_456_789, p - 1, p), 1);
        // 2^64 ≡ 1 (mod 2^64 - 1), so 2^(2^64 - 1) ≡ 2^63.
        assert_eq!(pow_mod(2, u64::MAX, u64::MAX), 1 << 63);
    }

    #[test]
    fn ex18_matches_trial_division_up_to_20000() {
        for n in 0..20_000u64 {
            assert_eq!(is_prime(n), trial_division(n), "n = {n}");
        }
    }

    #[test]
    fn ex18_carmichael_numbers_are_composite() {
        for n in [
            561u64, 1105, 1729, 2465, 2821, 6601, 8911, 41041, 825_265, 512_461,
        ] {
            assert!(
                !is_prime(n),
                "{n} is a Carmichael number (fools the Fermat test)"
            );
        }
    }

    #[test]
    fn ex18_strong_pseudoprimes_are_composite() {
        // Each is the smallest strong pseudoprime to an initial run of prime bases
        // (2 | 2,3 | 2,3,5 | 2,3,5,7 | 2..=23). Testing too few bases would accept them.
        for n in [
            2047u64,
            1_373_653,
            25_326_001,
            3_215_031_751,
            3_825_123_056_546_413_051,
        ] {
            assert!(!is_prime(n), "{n}");
        }
    }

    #[test]
    fn ex18_large_primes() {
        assert!(is_prime(1_000_000_007));
        assert!(is_prime(4_294_967_291));
        assert!(is_prime(18_446_744_073_709_551_557), "largest u64 prime");
        assert!(!is_prime(u64::MAX));
        assert!(is_prime((1 << 61) - 1), "Mersenne prime M61");
        assert!(
            !is_prime(((1u64 << 31) - 1) * ((1 << 31) - 1)),
            "square of a prime"
        );
    }

    #[test]
    fn ex18_next_prime() {
        assert_eq!(next_prime(0), Some(2));
        assert_eq!(next_prime(2), Some(2));
        assert_eq!(next_prime(14), Some(17));
        assert_eq!(next_prime(4_294_967_292), Some(4_294_967_311));
        assert_eq!(next_prime(18_446_744_073_709_551_558), None);
    }
}
