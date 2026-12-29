//! # ex10 — A module tree with deliberate visibility (★★)
//!
//! **Goal:** implement a tiny shop library spread across several files, and
//! *study* how the module tree, visibility modifiers, and re-exports shape its
//! public API.
//!
//! ```text
//! src/ex10_module_tree.rs          <- this file: `mod catalog; mod pricing; pub mod prelude;`
//! src/ex10_module_tree/
//!     catalog.rs                   <- Catalog, Product, ProductId (+ inline `mod ids`)
//!     pricing.rs                   <- Discount, PricingError, total_price (+ inline `mod rounding`)
//!     prelude.rs                   <- `pub use` of the commonly needed items
//! ```
//!
//! `catalog` and `pricing` are **private** modules: outside code can't write
//! `ex10_module_tree::catalog::Catalog`. The public paths are the re-exports
//! below. That lets us reorganize files freely without breaking users.
//!
//! **Visibility used here (find each one!):**
//! * private field `ProductId(u32)` — only `catalog` *and its descendants*
//!   (`catalog::ids`) can construct IDs.
//! * `pub(super)` — `ids::mint` is visible to `catalog` only.
//! * `pub(in crate::ex10_module_tree)` — `Catalog::price_of` is visible to
//!   sibling module `pricing`, but not to the rest of the crate.
//! * `pub(crate)` — `MAX_LINE_ITEMS` is crate-internal.
//!
//! **Your tasks:** implement every `todo!()` in `catalog.rs` and `pricing.rs`
//! (see the docs on each item). Then answer, without compiling: could
//! `crate::ex01_panic_or_result` call `Catalog::price_of`? (No — why?)
//!
//! **Run:** `cargo test -p m04-exercises ex10`

mod catalog;
pub mod prelude;
mod pricing;

// The public face of this module. Users write `ex10_module_tree::Catalog`.
pub use catalog::{Catalog, Product, ProductId};
pub use pricing::{Discount, PricingError, total_price};

/// Maximum number of order lines accepted by [`total_price`]. Crate-internal:
/// a tuning knob we don't want to promise to keep.
pub(crate) const MAX_LINE_ITEMS: usize = 100;

#[cfg(test)]
mod tests {
    // Tests use the prelude like a downstream user would.
    use super::prelude::*;

    fn shop() -> (Catalog, ProductId, ProductId) {
        let mut c = Catalog::new();
        let apple = c.add("apple", 50);
        let pear = c.add("pear", 120);
        (c, apple, pear)
    }

    #[test]
    fn ids_are_sequential_and_displayed() {
        let (c, apple, pear) = shop();
        assert_eq!(apple.get(), 1);
        assert_eq!(pear.get(), 2);
        assert_eq!(apple.to_string(), "P0001");
        assert_eq!(c.len(), 2);
        assert!(!c.is_empty());
        assert!(Catalog::new().is_empty());
    }

    #[test]
    fn lookup_products() {
        let (c, apple, _) = shop();
        let p = c.get(apple).unwrap();
        assert_eq!(p.name, "apple");
        assert_eq!(p.price_cents(), 50);
        assert_eq!(p.id(), apple);
    }

    #[test]
    fn unknown_id_from_another_catalog() {
        let (_, _, pear) = shop();
        let mut other = Catalog::new();
        other.add("only one", 1);
        assert!(other.get(pear).is_none());
    }

    #[test]
    fn total_without_discount() {
        let (c, apple, pear) = shop();
        assert_eq!(
            total_price(&c, &[(apple, 3), (pear, 1)], Discount::None),
            Ok(270)
        );
        assert_eq!(total_price(&c, &[], Discount::None), Ok(0));
    }

    #[test]
    fn percent_discount_rounds_in_customers_favor() {
        let (c, apple, pear) = shop();
        // subtotal 270, 10% = 27 -> 243
        assert_eq!(
            total_price(&c, &[(apple, 3), (pear, 1)], Discount::Percent(10)),
            Ok(243)
        );
        // subtotal 50, 33% = 16.5 -> discount floors to 16 -> 34
        assert_eq!(
            total_price(&c, &[(apple, 1)], Discount::Percent(33)),
            Ok(34)
        );
        assert_eq!(
            total_price(&c, &[(apple, 1)], Discount::Percent(100)),
            Ok(0)
        );
    }

    #[test]
    fn fixed_discount_never_goes_negative() {
        let (c, apple, _) = shop();
        assert_eq!(
            total_price(&c, &[(apple, 2)], Discount::FixedCents(30)),
            Ok(70)
        );
        assert_eq!(
            total_price(&c, &[(apple, 2)], Discount::FixedCents(500)),
            Ok(0)
        );
    }

    #[test]
    fn pricing_errors() {
        let (c, apple, _) = shop();
        let mut other = Catalog::new();
        let _ = other.add("a", 1);
        let _ = other.add("b", 1);
        let foreign = other.add("c", 1); // id 3 doesn't exist in `c`
        assert_eq!(
            total_price(&c, &[(foreign, 1)], Discount::None),
            Err(PricingError::UnknownProduct(foreign))
        );
        assert_eq!(
            total_price(&c, &[(apple, 1)], Discount::Percent(101)),
            Err(PricingError::InvalidPercent(101))
        );
        assert_eq!(
            PricingError::UnknownProduct(foreign).to_string(),
            "unknown product P0003"
        );
        assert_eq!(
            PricingError::InvalidPercent(150).to_string(),
            "discount percent must be 0..=100, got 150"
        );
    }

    #[test]
    fn overflow_is_an_error_not_a_panic() {
        let mut c = Catalog::new();
        let gold = c.add("gold bar", u64::MAX / 2);
        assert_eq!(
            total_price(&c, &[(gold, 3)], Discount::None),
            Err(PricingError::Overflow)
        );
        assert_eq!(PricingError::Overflow.to_string(), "order total overflowed");
    }

    #[test]
    fn too_many_lines() {
        let (c, apple, _) = shop();
        let lines = vec![(apple, 1); crate::ex10_module_tree::MAX_LINE_ITEMS + 1];
        assert_eq!(
            total_price(&c, &lines, Discount::None),
            Err(PricingError::TooManyLines(101))
        );
        let lines = vec![(apple, 1); crate::ex10_module_tree::MAX_LINE_ITEMS];
        assert_eq!(total_price(&c, &lines, Discount::None), Ok(5000));
    }

    #[test]
    fn reexports_are_the_same_types() {
        // The prelude and the module root name the *same* items.
        let c: crate::ex10_module_tree::Catalog = Catalog::new();
        assert!(c.is_empty());
        fn assert_error<E: std::error::Error>() {}
        assert_error::<crate::ex10_module_tree::PricingError>();
    }
}
