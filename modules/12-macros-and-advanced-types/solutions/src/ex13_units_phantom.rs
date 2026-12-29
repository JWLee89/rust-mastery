//! # ex13 — Units of measure with `PhantomData` and zero-sized markers
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** `Length<U>` is an `f64` tagged at the type level with its unit. Adding meters to feet
//! must be a **compile error**; converting must be explicit. The tag costs **zero bytes**.
//!
//! * Units: `Meters`, `Feet`, `Kilometers` — zero-sized marker types implementing the **sealed**
//!   trait `Unit` (`const TO_METERS: f64`, `const SYMBOL: &'static str`).
//! * `Length<U>`: `new`, `value`, `to::<V>()` (convert through meters), `Display` as
//!   `"{value} {SYMBOL}"` (honoring precision: `{:.1}` -> `"3.3 ft"`).
//! * Operators: `Length<U> + Length<U>`, `Length<U> - Length<U>`, `Length<U> * f64`,
//!   `Length<U> * Length<U> -> Area<U>`. `Sum` for iterators of `Length<U>`.
//! * `PartialEq`/`PartialOrd` between lengths of the **same** unit.
//! * `Area<U>`: `value()` and `Display` as `"{value} {SYMBOL}²"`.
//!
//! **Concepts:** `PhantomData<U>` to "use" a type parameter that has no runtime data (E0392
//! otherwise, see `broken/b05`), ZST markers, why `#[derive(PartialEq)]` is wrong here (it would
//! demand `U: PartialEq`), sealed traits, associated consts, conversions as explicit methods.
//!
//! **Hints (progressive):**
//! 1. `pub struct Length<U: Unit> { value: f64, unit: PhantomData<U> }`.
//! 2. Derive only what the markers satisfy: `Unit: Copy + Debug` lets `#[derive(Clone, Copy, Debug)]`
//!    work; write `PartialEq`/`PartialOrd` by hand so they compare `value` only.
//! 3. `to::<V>()`: `Length::new(self.value * U::TO_METERS / V::TO_METERS)`.
//! 4. `impl<U: Unit> Sum for Length<U>`: `iter.fold(Length::new(0.0), |a, b| a + b)`.
//! 5. Display with precision: `if let Some(p) = f.precision() { write!(f, "{:.*} {}", p, ..) }`.
//!
//! **Run:** `cargo test -p m12-exercises ex13`

use std::cmp::Ordering;
use std::fmt;
use std::iter::Sum;
use std::marker::PhantomData;
use std::ops::{Add, Mul, Sub};

mod sealed {
    pub trait Sealed {}
}

/// A unit of length. Sealed: the set of units is closed (only this module adds units), which
/// lets us rely on the constants being correct.
pub trait Unit: sealed::Sealed + Copy + fmt::Debug {
    /// How many meters one of this unit is.
    const TO_METERS: f64;
    const SYMBOL: &'static str;
}

/// Declares a zero-sized unit marker and its `Unit` impl. (A macro *producing types*: ex04 again.)
macro_rules! unit {
    ($name:ident, $to_m:expr, $sym:literal) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct $name;
        impl sealed::Sealed for $name {}
        impl Unit for $name {
            const TO_METERS: f64 = $to_m;
            const SYMBOL: &'static str = $sym;
        }
    };
}

unit!(Meters, 1.0, "m");
unit!(Feet, 0.3048, "ft");
unit!(Kilometers, 1000.0, "km");

/// A length in unit `U`. Same size and layout as `f64`.
#[derive(Clone, Copy, Debug)]
pub struct Length<U: Unit> {
    value: f64,
    // PhantomData<U> says "this struct logically contains a U" for the type checker (variance,
    // auto traits, drop check) while occupying 0 bytes. `PhantomData<fn() -> U>` is an alternative
    // that never affects Send/Sync/drop check; for a ZST unit marker either is fine.
    unit: PhantomData<U>,
}

impl<U: Unit> Length<U> {
    pub const fn new(value: f64) -> Self {
        Length {
            value,
            unit: PhantomData,
        }
    }

    pub const fn value(self) -> f64 {
        self.value
    }

    /// Explicit conversion. The target unit is chosen by turbofish or inference:
    /// `len.to::<Feet>()` or `let f: Length<Feet> = len.to();`.
    pub fn to<V: Unit>(self) -> Length<V> {
        Length::new(self.value * U::TO_METERS / V::TO_METERS)
    }
}

impl<U: Unit> PartialEq for Length<U> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<U: Unit> PartialOrd for Length<U> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.value.partial_cmp(&other.value)
    }
}

impl<U: Unit> Add for Length<U> {
    type Output = Length<U>;
    fn add(self, rhs: Self) -> Self {
        Length::new(self.value + rhs.value)
    }
}

impl<U: Unit> Sub for Length<U> {
    type Output = Length<U>;
    fn sub(self, rhs: Self) -> Self {
        Length::new(self.value - rhs.value)
    }
}

impl<U: Unit> Mul<f64> for Length<U> {
    type Output = Length<U>;
    fn mul(self, k: f64) -> Self {
        Length::new(self.value * k)
    }
}

impl<U: Unit> Mul for Length<U> {
    type Output = Area<U>;
    fn mul(self, rhs: Self) -> Area<U> {
        Area {
            value: self.value * rhs.value,
            unit: PhantomData,
        }
    }
}

impl<U: Unit> Sum for Length<U> {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Length::new(0.0), |a, b| a + b)
    }
}

impl<U: Unit> fmt::Display for Length<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match f.precision() {
            Some(p) => write!(f, "{:.*} {}", p, self.value, U::SYMBOL),
            None => write!(f, "{} {}", self.value, U::SYMBOL),
        }
    }
}

/// An area in square `U`.
#[derive(Clone, Copy, Debug)]
pub struct Area<U: Unit> {
    value: f64,
    unit: PhantomData<U>,
}

impl<U: Unit> Area<U> {
    pub const fn value(self) -> f64 {
        self.value
    }
}

impl<U: Unit> fmt::Display for Area<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}²", self.value, U::SYMBOL)
    }
}

// Alternative approaches: one newtype per unit (`struct Meters(f64)`, `struct Feet(f64)`) with
// `From` conversions. Simple, but every operator must be implemented N times (or by a macro);
// the generic `Length<U>` implements each operator once. Crates: `uom` (full dimensional
// analysis with type-level integers), `dimensioned`.

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn zero_cost() {
        assert_eq!(size_of::<Meters>(), 0);
        assert_eq!(size_of::<Length<Meters>>(), size_of::<f64>());
        assert_eq!(size_of::<Area<Feet>>(), 8);
    }

    #[test]
    fn construct_and_read() {
        let l = Length::<Meters>::new(2.5);
        assert_eq!(l.value(), 2.5);
        const K: Length<Kilometers> = Length::new(1.0); // `new` is a const fn
        assert_eq!(K.value(), 1.0);
    }

    #[test]
    fn same_unit_arithmetic() {
        let a = Length::<Meters>::new(3.0);
        let b = Length::<Meters>::new(1.5);
        assert_eq!((a + b).value(), 4.5);
        assert_eq!((a - b).value(), 1.5);
        assert_eq!((a * 2.0).value(), 6.0);
        assert_eq!((a * b).value(), 4.5);
        assert!(a > b);
        assert_eq!(a, Length::new(3.0));
    }

    #[test]
    fn conversions() {
        let m = Length::<Meters>::new(1.0);
        let ft: Length<Feet> = m.to();
        assert!(approx(ft.value(), 3.280839895013123));
        let km = Length::<Kilometers>::new(1.5).to::<Meters>();
        assert_eq!(km.value(), 1500.0);
        let round_trip = Length::<Feet>::new(10.0).to::<Kilometers>().to::<Feet>();
        assert!(approx(round_trip.value(), 10.0));
    }

    #[test]
    fn mixing_units_requires_conversion() {
        let run = Length::<Kilometers>::new(5.0);
        let walk = Length::<Meters>::new(250.0);
        // `run + walk` does not compile (expected `Length<Kilometers>`, found `Length<Meters>`).
        let total = run.to::<Meters>() + walk;
        assert_eq!(total.value(), 5250.0);
    }

    #[test]
    fn sum_of_lengths() {
        let laps = [1.0, 2.0, 3.5].map(Length::<Feet>::new);
        let total: Length<Feet> = laps.iter().copied().sum();
        assert_eq!(total.value(), 6.5);
        let none: Length<Feet> = std::iter::empty().sum();
        assert_eq!(none.value(), 0.0);
    }

    #[test]
    fn display() {
        assert_eq!(Length::<Meters>::new(3.5).to_string(), "3.5 m");
        assert_eq!(
            format!("{:.1}", Length::<Meters>::new(1.0).to::<Feet>()),
            "3.3 ft"
        );
        assert_eq!(format!("{:.3}", Length::<Kilometers>::new(2.0)), "2.000 km");
        let a = Length::<Meters>::new(2.0) * Length::<Meters>::new(3.0);
        assert_eq!(a.to_string(), "6 m²");
    }

    #[test]
    fn unit_constants() {
        assert_eq!(Feet::SYMBOL, "ft");
        assert_eq!(Kilometers::TO_METERS, 1000.0);
    }
}
