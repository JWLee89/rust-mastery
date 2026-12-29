//! # ex11 — Sealed trait + associated consts + `PhantomData`: type-safe lengths
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** `Length<U>` stores a value in some unit `U` (`Meters`, `Feet`, `Kilometers`). Units
//! are zero-sized marker types carrying associated consts. Adding meters to feet must be a
//! **compile error**; converting is explicit (`len.to::<Feet>()`). Finally, **seal** the `Unit`
//! trait so downstream crates cannot add units (we may rely on the closed set).
//!
//! **Concepts:** sealed-trait pattern (public trait with a supertrait in a private module),
//! associated consts, zero-sized types, `PhantomData<U>`, generic methods with turbofish,
//! `impl<U: Unit> Add for Length<U>` (same unit only), manual trait impls to avoid derive's
//! unnecessary `U: Clone` bounds.
//!
//! **Hints (progressive):**
//! 1. Sealing: `mod private { pub trait Sealed {} }` then `pub trait Unit: private::Sealed`.
//!    Implement `Sealed` for your three units. Outsiders can *name* `Unit` and use it as a bound
//!    but cannot implement it, because they cannot name `private::Sealed`.
//! 2. `to::<V>()`: convert through the base unit: `value * U::METERS / V::METERS`.
//! 3. `#[derive(Clone, Copy, PartialEq)]` on `Length<U>` adds `U: Clone`/`U: Copy`/... bounds to
//!    the generated impls, so inside `fn total<U: Unit>` the compiler can't prove
//!    `Length<U>: Copy` (E0507 "cannot move out of a shared reference"). Write those impls by
//!    hand with only the `U: Unit` bound. The `compile_fail` doc test below checks the sealing.
//! 4. `Display`: `"{value} {U::SYMBOL}"`, honoring precision: `format!("{:.1}", len)` should
//!    print one decimal. Forward with `fmt::Display::fmt(&self.value, f)` then write the symbol.
//!
//! ```compile_fail
//! // Downstream code must NOT be able to implement `Unit` once it's sealed:
//! use m06_exercises::ex11_sealed_units::Unit;
//! struct Furlong;
//! impl Unit for Furlong {
//!     const SYMBOL: &'static str = "fur";
//!     const METERS: f64 = 201.168;
//! }
//! ```
//!
//! **Run:** `cargo test -p m06-exercises ex11`

use std::fmt;
use std::marker::PhantomData;
use std::ops::{Add, Sub};

// TODO: seal this trait (see hint 1). Right now any downstream crate can implement `Unit`,
// so the `compile_fail` doc test above *compiles* and therefore FAILS. Run the doc tests with
// `cargo test -p m06-exercises --doc ex11`.

/// A length unit. Should be sealed: only the units in this module may exist.
pub trait Unit {
    const SYMBOL: &'static str;
    /// How many meters one of this unit is.
    const METERS: f64;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meters;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Feet;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kilometers;

impl Unit for Meters {
    const SYMBOL: &'static str = "m";
    const METERS: f64 = 1.0;
}
impl Unit for Feet {
    const SYMBOL: &'static str = "ft";
    const METERS: f64 = 0.3048;
}
impl Unit for Kilometers {
    const SYMBOL: &'static str = "km";
    const METERS: f64 = 1000.0;
}

/// `PhantomData<U>` tells the compiler "this type logically involves `U`" without storing one.
/// Size of `Length<U>` == size of `f64` (8 bytes): the marker is zero-sized.
pub struct Length<U: Unit> {
    value: f64,
    unit: PhantomData<U>,
}

impl<U: Unit> Clone for Length<U> {
    fn clone(&self) -> Self {
        todo!()
    }
}
impl<U: Unit> Copy for Length<U> {}
impl<U: Unit> PartialEq for Length<U> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}
impl<U: Unit> PartialOrd for Length<U> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        todo!()
    }
}
impl<U: Unit> fmt::Debug for Length<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl<U: Unit> Length<U> {
    pub const fn new(value: f64) -> Self {
        todo!()
    }

    pub fn value(self) -> f64 {
        todo!()
    }

    /// Explicit, type-directed conversion. Monomorphized per `(U, V)` pair; the division of two
    /// consts folds at compile time.
    pub fn to<V: Unit>(self) -> Length<V> {
        todo!()
    }

    pub fn symbol(self) -> &'static str {
        todo!()
    }
}

impl<U: Unit> Add for Length<U> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        todo!()
    }
}

impl<U: Unit> Sub for Length<U> {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        todo!()
    }
}

impl<U: Unit> fmt::Display for Length<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Generic over any unit: total of a slice, in that unit.
pub fn total<U: Unit>(parts: &[Length<U>]) -> Length<U> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn construct_and_read() {
        let l = Length::<Meters>::new(3.5);
        assert_eq!(l.value(), 3.5);
        assert_eq!(l.symbol(), "m");
    }

    #[test]
    fn same_unit_arithmetic() {
        let a = Length::<Feet>::new(3.0);
        let b = Length::<Feet>::new(4.5);
        assert_eq!((a + b).value(), 7.5);
        assert_eq!((b - a).value(), 1.5);
    }

    #[test]
    fn conversions() {
        let one_km = Length::<Kilometers>::new(1.0);
        assert!(close(one_km.to::<Meters>().value(), 1000.0));
        let ft: Length<Feet> = Length::<Meters>::new(0.3048).to();
        assert!(close(ft.value(), 1.0));
        let round_trip = Length::<Feet>::new(5280.0).to::<Kilometers>().to::<Feet>();
        assert!(close(round_trip.value(), 5280.0));
    }

    #[test]
    fn display_with_precision() {
        assert_eq!(Length::<Meters>::new(2.0).to_string(), "2 m");
        assert_eq!(format!("{:.1}", Length::<Kilometers>::new(1.25)), "1.2 km");
        assert_eq!(format!("{:.3}", Length::<Meters>::new(1.0).to::<Feet>()), "3.281 ft");
    }

    #[test]
    fn total_generic() {
        let parts = [Length::<Meters>::new(1.0), Length::new(2.0), Length::new(3.5)];
        assert_eq!(total(&parts).value(), 6.5);
        assert_eq!(total::<Feet>(&[]).value(), 0.0);
    }

    #[test]
    fn generic_code_can_copy_and_compare() {
        fn longest<U: Unit>(xs: &[Length<U>]) -> Option<Length<U>> {
            // Needs `Length<U>: Copy + PartialOrd` for *any* `U: Unit`.
            xs.iter().copied().fold(None, |best, x| match best {
                Some(b) if b >= x => Some(b),
                _ => Some(x),
            })
        }
        let xs = [Length::<Feet>::new(2.0), Length::new(9.0), Length::new(4.0)];
        assert_eq!(longest(&xs), Some(Length::new(9.0)));
        assert_eq!(format!("{:?}", Length::<Meters>::new(1.5)), "Length(1.5 m)");
    }

    #[test]
    fn zero_cost_marker() {
        assert_eq!(std::mem::size_of::<Length<Meters>>(), std::mem::size_of::<f64>());
        assert_eq!(std::mem::size_of::<Meters>(), 0);
        assert_eq!(<Kilometers as Unit>::METERS, 1000.0);
    }
}
