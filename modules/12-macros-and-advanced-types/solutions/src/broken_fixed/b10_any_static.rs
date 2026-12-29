//! b10 — E0310: the parameter type `T` may not live long enough.
//!
//! **Why it fails:** `Box<dyn Any>` means `Box<dyn Any + 'static>`, and `Any` itself is
//! `trait Any: 'static`. `Any` works by comparing `TypeId`s, and `TypeId` ignores lifetimes:
//! `&'a str` and `&'static str` have the same `TypeId`. If borrowed types were allowed, you could
//! erase a short-lived `&'a str` and downcast it back as `&'static str`, a use-after-free. So
//! `Any` is restricted to types with no non-`'static` borrows.
//!
//! **Fix:** `T: 'static` (or equivalently `T: Any`).

use std::any::Any;

pub fn erase<T: 'static>(value: T) -> Box<dyn Any> {
    Box::new(value)
}

#[cfg(test)]
mod tests {
    #[test]
    fn round_trips() {
        let b = super::erase(42u8);
        assert_eq!(b.downcast_ref::<u8>(), Some(&42));
        assert!(b.downcast_ref::<i32>().is_none());
    }
}
