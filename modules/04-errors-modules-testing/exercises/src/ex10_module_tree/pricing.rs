//! Pricing engine. Uses the catalog through a sibling path (`super::catalog`).

use std::error::Error;
use std::fmt;

use super::MAX_LINE_ITEMS;
use super::catalog::{Catalog, ProductId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discount {
    None,
    /// 0..=100 percent off the subtotal. The discount amount is rounded
    /// *down* (so the customer pays the rounded-up total — be conservative
    /// with money you give away).
    Percent(u8),
    /// Fixed amount off; the total never goes below zero.
    FixedCents(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PricingError {
    UnknownProduct(ProductId),
    InvalidPercent(u8),
    TooManyLines(usize),
    Overflow,
}

impl fmt::Display for PricingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl Error for PricingError {}

/// Total price in cents for `items` (product, quantity) after `discount`.
///
/// # Errors
/// `TooManyLines` (> `MAX_LINE_ITEMS`), `UnknownProduct`, `InvalidPercent`,
/// or `Overflow` if the subtotal doesn't fit in `u64`.
pub fn total_price(
    catalog: &Catalog,
    items: &[(ProductId, u32)],
    discount: Discount,
) -> Result<u64, PricingError> {
    todo!()
}

/// Inline child module: implementation detail of `pricing`.
mod rounding {
    /// `amount * pct / 100`, rounded down, computed in u128 so it can't
    /// overflow. `pub(super)` = visible to `pricing` only.
    pub(super) fn percent_of(amount: u64, pct: u8) -> u64 {
        todo!()
    }
}
