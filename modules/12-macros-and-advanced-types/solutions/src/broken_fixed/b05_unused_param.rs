//! b05 — E0392: type parameter `U` is never used.
//!
//! **Why it fails:** the compiler must know the *variance* of every generic parameter (how
//! `Length<A>` relates to `Length<B>` when `A` relates to `B`) and whether `Length<U>` owns a `U`
//! for drop checking. Both are inferred from the fields. With no field mentioning `U`, there is
//! nothing to infer from, so the parameter is rejected.
//!
//! **Fix:** add a `PhantomData<U>` field. It is a zero-sized type that tells the compiler "act as
//! if I contain a `U`" (covariant, owns `U`). For pure tags, `PhantomData<fn() -> U>` is also
//! common: still covariant, but never affects `Send`/`Sync` or drop check. Either way the size
//! stays 8 bytes.

use std::marker::PhantomData;

pub struct Meters;

pub struct Length<U> {
    pub value: f64,
    _unit: PhantomData<U>,
}

pub fn ten_meters() -> Length<Meters> {
    Length {
        value: 10.0,
        _unit: PhantomData,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_cost_tag() {
        assert_eq!(std::mem::size_of::<Length<Meters>>(), 8);
        assert_eq!(ten_meters().value, 10.0);
    }
}
