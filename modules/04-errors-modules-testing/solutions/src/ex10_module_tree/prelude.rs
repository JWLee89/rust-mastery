//! `use crate::ex10_module_tree::prelude::*;` brings in everything a typical
//! caller needs. Preludes are for *convenience*; keep them small and only
//! include items that are used together almost every time.

pub use super::{Catalog, Discount, PricingError, Product, ProductId, total_price};
