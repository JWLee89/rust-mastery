//! Product catalog. Private module: reachable from outside only via the
//! re-exports in `ex10_module_tree.rs`.

use std::fmt;

/// Opaque product identifier. The field is private, so code outside this
/// module (and its children) cannot fabricate IDs — a *capability* enforced
/// by the module system at zero runtime cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProductId(u32);

impl ProductId {
    /// The numeric value (starting at 1 within a catalog).
    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for ProductId {
    /// Formats as `P` followed by at least 4 zero-padded digits: `P0001`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "P{:04}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    id: ProductId,
    /// Public: any string is a valid name, no invariant to protect.
    pub name: String,
    /// Private: changing a price would need validation/auditing; read-only
    /// from outside via [`Product::price_cents`].
    price_cents: u64,
}

impl Product {
    pub fn id(&self) -> ProductId {
        self.id
    }

    pub fn price_cents(&self) -> u64 {
        self.price_cents
    }
}

#[derive(Debug, Default)]
pub struct Catalog {
    products: Vec<Product>,
    counter: u32,
}

impl Catalog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a product; IDs are assigned sequentially starting at 1.
    pub fn add(&mut self, name: impl Into<String>, price_cents: u64) -> ProductId {
        let id = ids::mint(&mut self.counter);
        self.products.push(Product {
            id,
            name: name.into(),
            price_cents,
        });
        id
    }

    pub fn get(&self, id: ProductId) -> Option<&Product> {
        // IDs are dense and start at 1, so the index is `id - 1`: O(1) lookup
        // instead of a linear search. `checked_sub` + `get` keep it panic-free
        // even for IDs minted by a *different* catalog.
        let idx = usize::try_from(id.0.checked_sub(1)?).ok()?;
        self.products.get(idx)
    }

    pub fn len(&self) -> usize {
        self.products.len()
    }

    pub fn is_empty(&self) -> bool {
        self.products.is_empty()
    }

    /// Price lookup for the pricing engine. Visible within
    /// `ex10_module_tree` (so `pricing` can use it), but not to the rest of
    /// the crate.
    pub(in crate::ex10_module_tree) fn price_of(&self, id: ProductId) -> Option<u64> {
        self.get(id).map(Product::price_cents)
    }
}

/// ID minting lives in a child module. Children can see their ancestors'
/// private items — that's why `ids` may call the private `ProductId(..)`
/// constructor.
mod ids {
    use super::ProductId;

    /// `pub(super)`: callable from `catalog`, invisible everywhere else.
    pub(super) fn mint(counter: &mut u32) -> ProductId {
        // Overflowing 4 billion products is a bug, not an expected condition.
        *counter = counter.checked_add(1).expect("product id space exhausted");
        ProductId(*counter)
    }
}
