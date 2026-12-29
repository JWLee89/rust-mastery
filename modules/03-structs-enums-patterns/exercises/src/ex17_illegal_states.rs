//! # Exercise 17 — Make illegal states unrepresentable (★★★)
//!
//! **Goal:** replace a "bag of optional fields + status string" design with an
//! enum where each state carries exactly the data that exists in that state.
//! Then the compiler, not code review, guarantees "a shipped order always has a
//! tracking number" and "a cart never has a payment time".
//!
//! The legacy design (do not implement it — just notice how many of its
//! 2^4 × N combinations are nonsense):
//!
//! ```ignore
//! struct LegacyOrder {
//!     status: String,               // "cart" | "placed" | "paid" | ... | typo?
//!     items: Vec<String>,
//!     placed_at: Option<u64>,       // must be Some once placed... hopefully
//!     paid_at: Option<u64>,
//!     tracking: Option<String>,     // Some only when shipped/delivered
//!     cancel_reason: Option<String>,
//! }
//! ```
//!
//! **Your design** (already declared below): `Order` is an enum
//! `Cart -> Placed -> Paid -> Shipped -> Delivered`, plus `Cancelled`.
//!
//! **Rules** (transitions consume `self` and return `Result<Order, Transition>`;
//! on error, the *unchanged* order is handed back inside the error so nothing is lost):
//! * `add_item(item)`: only in `Cart`.
//! * `place(at)`: `Cart` with at least one item -> `Placed`. Empty cart -> error.
//! * `pay(at)`: `Placed` -> `Paid`. `at` must be >= `placed_at`, else error.
//! * `ship(tracking)`: `Paid` -> `Shipped`. Tracking must be non-empty.
//! * `deliver()`: `Shipped` -> `Delivered`.
//! * `cancel(reason)`: `Cart`, `Placed`, `Paid` -> `Cancelled`; a cancelled
//!   paid order records `refund_due: true`. Shipped/Delivered/Cancelled -> error.
//! * Queries: `status()`, `items()`, `tracking()`, `is_terminal()`.
//!
//! The error type [`Transition`] carries the rejected order and a reason enum.
//!
//! **Hints (progressive):**
//! 1. Pattern: `match self { Order::Cart { items } if !items.is_empty() => Ok(..), other => Err(Transition::new(other, Why::..)) }`.
//!    Careful: a guard can't move out of the binding — borrowing in the guard
//!    (`!items.is_empty()`) is fine.
//! 2. For `add_item(self, ..)`, use `mut items` in the pattern:
//!    `Order::Cart { mut items } => { items.push(..); Ok(Order::Cart { items }) }`.
//! 3. `items()` returns `&[String]`. Every variant (even `Cancelled`) keeps its
//!    items, so a single or-pattern over all six variants works.
//! 4. `cart @ Order::Cart { .. } => reject(cart, ..)` binds the *whole* value
//!    while still checking its variant.
//!
//! **Run:** `cargo test -p m03-exercises ex17`

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    Cart {
        items: Vec<String>,
    },
    Placed {
        items: Vec<String>,
        placed_at: u64,
    },
    Paid {
        items: Vec<String>,
        placed_at: u64,
        paid_at: u64,
    },
    Shipped {
        items: Vec<String>,
        paid_at: u64,
        tracking: String,
    },
    Delivered {
        items: Vec<String>,
        tracking: String,
    },
    Cancelled {
        items: Vec<String>,
        reason: String,
        refund_due: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The operation is not allowed in the current state.
    WrongState,
    EmptyCart,
    PaidBeforePlaced,
    EmptyTracking,
}

/// A rejected transition: the order comes back untouched, plus the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    pub order: Order,
    pub why: Why,
}

fn reject(order: Order, why: Why) -> Result<Order, Transition> {
    Err(Transition { order, why })
}

impl Order {
    pub fn new() -> Self {
        Order::Cart { items: Vec::new() }
    }

    pub fn add_item(self, item: &str) -> Result<Order, Transition> {
        todo!()
    }

    pub fn place(self, at: u64) -> Result<Order, Transition> {
        todo!()
    }

    pub fn pay(self, at: u64) -> Result<Order, Transition> {
        todo!()
    }

    pub fn ship(self, tracking: &str) -> Result<Order, Transition> {
        todo!()
    }

    pub fn deliver(self) -> Result<Order, Transition> {
        todo!()
    }

    pub fn cancel(self, reason: &str) -> Result<Order, Transition> {
        todo!()
    }

    pub fn status(&self) -> &'static str {
        todo!()
    }

    pub fn items(&self) -> &[String] {
        todo!()
    }

    /// Only shipped/delivered orders have tracking — and they *always* do.
    pub fn tracking(&self) -> Option<&str> {
        todo!()
    }

    pub fn is_terminal(&self) -> bool {
        todo!()
    }
}

impl Default for Order {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed() -> Order {
        Order::new()
            .add_item("book")
            .and_then(|o| o.add_item("pen"))
            .and_then(|o| o.place(100))
            .unwrap()
    }

    #[test]
    fn happy_path() {
        let o = placed();
        assert_eq!(o.status(), "placed");
        let o = o.pay(105).unwrap();
        assert_eq!(o.status(), "paid");
        assert_eq!(o.tracking(), None);
        let o = o.ship("TRK-1").unwrap();
        assert_eq!(o.tracking(), Some("TRK-1"));
        assert!(!o.is_terminal());
        let o = o.deliver().unwrap();
        assert_eq!(o.status(), "delivered");
        assert_eq!(o.tracking(), Some("TRK-1"));
        assert_eq!(o.items(), ["book", "pen"]);
        assert!(o.is_terminal());
    }

    #[test]
    fn chained_with_and_then() {
        let r = placed()
            .pay(100)
            .and_then(|o| o.ship("X"))
            .and_then(Order::deliver);
        assert_eq!(r.map(|o| o.status()), Ok("delivered"));
    }

    #[test]
    fn empty_cart_cannot_be_placed() {
        let err = Order::new().place(1).unwrap_err();
        assert_eq!(err.why, Why::EmptyCart);
        assert_eq!(err.order, Order::new()); // handed back unchanged
    }

    #[test]
    fn add_item_only_in_cart() {
        let err = placed().add_item("x").unwrap_err();
        assert_eq!(err.why, Why::WrongState);
        assert_eq!(err.order, placed());
    }

    #[test]
    fn pay_time_validated() {
        let err = placed().pay(99).unwrap_err();
        assert_eq!(err.why, Why::PaidBeforePlaced);
        assert_eq!(err.order.status(), "placed");
        assert!(placed().pay(100).is_ok());
        assert_eq!(Order::new().pay(1).unwrap_err().why, Why::WrongState);
    }

    #[test]
    fn ship_requires_tracking_and_payment() {
        let paid = placed().pay(101).unwrap();
        let err = paid.clone().ship("").unwrap_err();
        assert_eq!(err.why, Why::EmptyTracking);
        assert_eq!(err.order, paid);
        assert_eq!(placed().ship("T").unwrap_err().why, Why::WrongState);
    }

    #[test]
    fn deliver_only_when_shipped() {
        assert_eq!(placed().deliver().unwrap_err().why, Why::WrongState);
    }

    #[test]
    fn cancel_rules() {
        let c = Order::new().cancel("changed mind").unwrap();
        assert_eq!(
            c,
            Order::Cancelled {
                items: vec![],
                reason: "changed mind".into(),
                refund_due: false
            }
        );
        assert!(c.is_terminal());

        let c = placed().cancel("x").unwrap();
        assert!(matches!(c, Order::Cancelled { refund_due: false, .. }));
        assert_eq!(c.items(), ["book", "pen"]);

        let c = placed().pay(100).unwrap().cancel("x").unwrap();
        assert!(matches!(c, Order::Cancelled { refund_due: true, .. }));

        let shipped = placed().pay(100).unwrap().ship("T").unwrap();
        assert_eq!(shipped.cancel("late").unwrap_err().why, Why::WrongState);
        assert_eq!(c.cancel("again").unwrap_err().why, Why::WrongState);
    }

    #[test]
    fn default_is_empty_cart() {
        assert_eq!(Order::default().status(), "cart");
        assert!(Order::default().items().is_empty());
    }
}
