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
        match self {
            PricingError::UnknownProduct(id) => write!(f, "unknown product {id}"),
            PricingError::InvalidPercent(p) => {
                write!(f, "discount percent must be 0..=100, got {p}")
            }
            PricingError::TooManyLines(n) => {
                write!(f, "order has {n} lines, maximum is {MAX_LINE_ITEMS}")
            }
            PricingError::Overflow => f.write_str("order total overflowed"),
        }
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
    if items.len() > MAX_LINE_ITEMS {
        return Err(PricingError::TooManyLines(items.len()));
    }

    let mut subtotal: u64 = 0;
    for &(id, qty) in items {
        let price = catalog
            .price_of(id)
            .ok_or(PricingError::UnknownProduct(id))?;
        // Money math: checked arithmetic, never wrap silently.
        let line = price
            .checked_mul(u64::from(qty))
            .ok_or(PricingError::Overflow)?;
        subtotal = subtotal.checked_add(line).ok_or(PricingError::Overflow)?;
    }

    match discount {
        Discount::None => Ok(subtotal),
        Discount::Percent(p) if p > 100 => Err(PricingError::InvalidPercent(p)),
        Discount::Percent(p) => Ok(subtotal - rounding::percent_of(subtotal, p)),
        Discount::FixedCents(c) => Ok(subtotal.saturating_sub(c)),
    }
}

/// Inline child module: implementation detail of `pricing`.
mod rounding {
    /// `amount * pct / 100`, rounded down, computed in u128 so it can't
    /// overflow. `pub(super)` = visible to `pricing` only.
    pub(super) fn percent_of(amount: u64, pct: u8) -> u64 {
        // amount * pct / 100 <= amount when pct <= 100, so the cast back is lossless.
        (u128::from(amount) * u128::from(pct) / 100) as u64
    }
}
