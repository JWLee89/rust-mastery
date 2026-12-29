//! # ex04 — Temperature conversion & floating point  (★ warmup)
//!
//! **Goal:** simple arithmetic functions on `f64`, a `const`, and a table built
//! from a stepped range. Notice the tests compare floats with a tolerance.
//!
//! **Concepts:** `f64` literals, no implicit int->float conversion, `const`,
//! `f64::from(i32)`, `step_by`, `#[should_panic]`.
//!
//! **Hints:**
//! 1. F = C × 9/5 + 32. Write `9.0 / 5.0`, not `9 / 5`.
//! 2. K = C + 273.15. Reuse `ABSOLUTE_ZERO_C`.
//! 3. `(from..=to).step_by(step)` yields every `step`-th value; `step_by(0)` panics for you.
//! 4. Convert `i32` to `f64` with `f64::from(c)`.
//!
//! **Run:** `cargo test -p m00-exercises ex04`

/// Absolute zero in Celsius.
pub const ABSOLUTE_ZERO_C: f64 = -273.15;

/// Celsius -> Fahrenheit.
pub fn c_to_f(c: f64) -> f64 {
    todo!()
}

/// Fahrenheit -> Celsius.
pub fn f_to_c(f: f64) -> f64 {
    todo!()
}

/// Celsius -> Kelvin.
pub fn c_to_k(c: f64) -> f64 {
    todo!()
}

/// Kelvin -> Celsius.
pub fn k_to_c(k: f64) -> f64 {
    todo!()
}

/// `(celsius, fahrenheit)` pairs for `from..=to` every `step` degrees.
/// Empty if `from > to`. Panics if `step == 0`.
pub fn celsius_table(from: i32, to: i32, step: usize) -> Vec<(i32, f64)> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Floats should be compared with a tolerance, not `==`
    /// (clippy::float_cmp, pedantic, warns about exact comparisons).
    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn freezing_and_boiling() {
        assert!(approx(c_to_f(0.0), 32.0));
        assert!(approx(c_to_f(100.0), 212.0));
        assert!(approx(f_to_c(32.0), 0.0));
        assert!(approx(f_to_c(212.0), 100.0));
    }

    #[test]
    fn minus_forty_is_the_same() {
        assert!(approx(c_to_f(-40.0), -40.0));
        assert!(approx(f_to_c(-40.0), -40.0));
    }

    #[test]
    fn body_temperature() {
        assert!(approx(c_to_f(37.0), 98.6));
    }

    #[test]
    fn kelvin_round_trip() {
        assert!(approx(c_to_k(0.0), 273.15));
        assert!(approx(k_to_c(0.0), ABSOLUTE_ZERO_C));
        for c in [-50.0, 0.0, 21.5, 1000.0] {
            assert!(approx(k_to_c(c_to_k(c)), c));
        }
    }

    #[test]
    fn round_trip_c_f_c() {
        for c in [-273.15, -1.5, 0.0, 36.6, 451.0] {
            assert!(approx(f_to_c(c_to_f(c)), c), "c = {c}");
        }
    }

    #[test]
    fn table_inclusive_with_step() {
        let t = celsius_table(0, 100, 50);
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].0, 0);
        assert!(approx(t[0].1, 32.0));
        assert_eq!(t[1].0, 50);
        assert!(approx(t[1].1, 122.0));
        assert_eq!(t[2].0, 100);
        assert!(approx(t[2].1, 212.0));
    }

    #[test]
    fn table_step_does_not_overshoot() {
        let t = celsius_table(0, 10, 4);
        let cs: Vec<i32> = t.iter().map(|&(c, _)| c).collect();
        assert_eq!(cs, [0, 4, 8]);
    }

    #[test]
    fn table_empty_when_reversed() {
        assert!(celsius_table(10, 0, 1).is_empty());
    }

    #[test]
    // `expected` matches a substring of the panic message. Without it, the
    // `todo!()` stub ("not yet implemented") would make this test pass too.
    #[should_panic(expected = "step")]
    fn table_zero_step_panics() {
        celsius_table(0, 10, 0);
    }
}
