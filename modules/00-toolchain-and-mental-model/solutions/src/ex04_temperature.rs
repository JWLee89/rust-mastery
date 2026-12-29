//! Solution: ex04 — Temperature conversion & floating point.
//!
//! Alternative approaches: newtypes (`struct Celsius(f64)`) would make it
//! impossible to pass Fahrenheit where Celsius is expected — see ex10 and module 03.

/// Absolute zero in Celsius.
pub const ABSOLUTE_ZERO_C: f64 = -273.15;

pub fn c_to_f(c: f64) -> f64 {
    // `9.0 / 5.0` — both literals must be floats; Rust never converts
    // integers to floats implicitly (`9 / 5` would be integer 1 and a type error here).
    c * 9.0 / 5.0 + 32.0
}

pub fn f_to_c(f: f64) -> f64 {
    (f - 32.0) * 5.0 / 9.0
}

pub fn c_to_k(c: f64) -> f64 {
    c - ABSOLUTE_ZERO_C
}

pub fn k_to_c(k: f64) -> f64 {
    k + ABSOLUTE_ZERO_C
}

/// `(celsius, fahrenheit)` pairs from `from` to `to` inclusive, every `step` degrees.
///
/// # Panics
/// Panics if `step == 0` (propagated from `Iterator::step_by`).
pub fn celsius_table(from: i32, to: i32, step: usize) -> Vec<(i32, f64)> {
    // `f64::from(i32)` is a lossless conversion; prefer it over `as f64`
    // (clippy::cast_lossless, pedantic) because it cannot silently truncate.
    (from..=to)
        .step_by(step)
        .map(|c| (c, c_to_f(f64::from(c))))
        .collect()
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
