//! # Exercise 16 — Vending machine (★★★)
//!
//! **Goal:** a realistic state machine where each action produces a typed
//! *outcome*: credit accepted, item dispensed with change, money refunded, or a
//! precise rejection. All the "what can happen" knowledge lives in enums, so
//! the caller (a UI, a test) just matches on the result.
//!
//! **Concepts:** state enum stored inside a struct, `&mut self` transitions,
//! `std::mem::replace` / `Copy` states, enums as rich return values, nested
//! enum matching on `(state, action)`, greedy change-making, `Option<&mut T>`
//! lookups, keeping invariants (credit is only ever held in `HasCredit`).
//!
//! **Rules**
//! * Coins: Nickel 5¢, Dime 10¢, Quarter 25¢, Dollar 100¢.
//! * States: `Idle`, `HasCredit { cents }` (cents > 0 always), `OutOfService`.
//! * `Insert(coin)`: Idle/HasCredit -> HasCredit with credit increased;
//!   returns `Accepted { credit }`. OutOfService -> the coin drops straight
//!   back out: `Refunded(vec![coin])`.
//! * `Select(code)`, in order of checks:
//!   OutOfService -> `Rejected(OutOfService)`; unknown code -> `Rejected(UnknownCode)`;
//!   stock 0 -> `Rejected(SoldOut)`; Idle -> `Rejected(NoCredit)`;
//!   credit < price -> `Rejected(InsufficientCredit { missing })`;
//!   otherwise decrement stock, go Idle and return
//!   `Dispensed { item, change }` with change in coins (see below).
//! * `Cancel`: HasCredit -> Idle, `Refunded(coins for the credit)`;
//!   Idle -> `Rejected(NoCredit)`; OutOfService -> `Rejected(OutOfService)`.
//! * `Service { on: false }` takes the machine out of service (refunding any
//!   credit: `Refunded(..)`, or `Refunded(vec![])` if none). `Service { on: true }`
//!   puts it back to Idle (`Refunded(vec![])`) — also when already in service.
//! * Change: greedy, largest coin first, *never* Dollars (the machine only
//!   pays out Quarters, Dimes, Nickels). All prices are multiples of 5.
//!
//! **Hints (progressive):**
//! 1. Make `State` `Copy`; then `match (self.state, action)` copies the state
//!    out and you can freely assign `self.state = ..` inside arms.
//! 2. Look up the slot with `self.slots.iter_mut().find(|s| s.code == code)`.
//!    Borrowing tip: compute everything you need from the slot, then update
//!    `self.state` after the slot borrow ends.
//! 3. `make_change(mut cents: u32) -> Vec<Coin>`: loop over
//!    `[Quarter, Dime, Nickel]`, `while cents >= c.cents() { .. }`.
//!
//! **Run:** `cargo test -p m03-exercises ex16`

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coin {
    Nickel,
    Dime,
    Quarter,
    Dollar,
}

impl Coin {
    pub fn cents(self) -> u32 {
        match self {
            Coin::Nickel => 5,
            Coin::Dime => 10,
            Coin::Quarter => 25,
            Coin::Dollar => 100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    HasCredit { cents: u32 },
    OutOfService,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Insert(Coin),
    Select(String),
    Cancel,
    Service { on: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reject {
    OutOfService,
    UnknownCode,
    SoldOut,
    NoCredit,
    InsufficientCredit { missing: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Accepted { credit: u32 },
    Dispensed { item: String, change: Vec<Coin> },
    Refunded(Vec<Coin>),
    Rejected(Reject),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub code: String,
    pub name: String,
    pub price: u32,
    pub stock: u32,
}

impl Slot {
    pub fn new(code: &str, name: &str, price: u32, stock: u32) -> Self {
        Self {
            code: code.into(),
            name: name.into(),
            price,
            stock,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Machine {
    slots: Vec<Slot>,
    state: State,
}

/// Greedy change in Quarters, Dimes, Nickels (largest first).
pub fn make_change(mut cents: u32) -> Vec<Coin> {
    let mut coins = Vec::new();
    // Greedy is optimal for the canonical 25/10/5 system (not for every
    // coin system — e.g. {1, 3, 4} for 6 — where you'd need DP).
    for coin in [Coin::Quarter, Coin::Dime, Coin::Nickel] {
        while cents >= coin.cents() {
            cents -= coin.cents();
            coins.push(coin);
        }
    }
    debug_assert_eq!(cents, 0, "prices and coins are multiples of 5");
    coins
}

impl Machine {
    pub fn new(slots: Vec<Slot>) -> Self {
        Self {
            slots,
            state: State::Idle,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn stock(&self, code: &str) -> Option<u32> {
        self.slots.iter().find(|s| s.code == code).map(|s| s.stock)
    }

    /// Credit currently held (0 unless `HasCredit`).
    pub fn credit(&self) -> u32 {
        match self.state {
            State::HasCredit { cents } => cents,
            State::Idle | State::OutOfService => 0,
        }
    }

    pub fn handle(&mut self, action: Action) -> Outcome {
        use Outcome::*;
        use State::*;
        // `self.state` is Copy, so this match copies it; arms may then assign
        // `self.state` freely. The action is matched by value: `Select(code)`
        // moves the String out of `action`, no clone.
        match (self.state, action) {
            (OutOfService, Action::Insert(coin)) => Refunded(vec![coin]),
            (OutOfService, Action::Select(_) | Action::Cancel) => Rejected(Reject::OutOfService),

            (Idle, Action::Insert(coin)) => self.credit_to(coin.cents()),
            (HasCredit { cents }, Action::Insert(coin)) => self.credit_to(cents + coin.cents()),

            (Idle | HasCredit { .. }, Action::Select(code)) => self.select(&code),

            (HasCredit { cents }, Action::Cancel) => {
                self.state = Idle;
                Refunded(make_change(cents))
            }
            (Idle, Action::Cancel) => Rejected(Reject::NoCredit),

            (state, Action::Service { on }) => {
                let refund = match state {
                    HasCredit { cents } => make_change(cents),
                    Idle | OutOfService => Vec::new(),
                };
                self.state = if on { Idle } else { OutOfService };
                Refunded(refund)
            }
        }
    }

    fn credit_to(&mut self, cents: u32) -> Outcome {
        self.state = State::HasCredit { cents };
        Outcome::Accepted { credit: cents }
    }

    fn select(&mut self, code: &str) -> Outcome {
        let credit = self.credit(); // read before borrowing `self.slots` mutably
        let Some(slot) = self.slots.iter_mut().find(|s| s.code == code) else {
            return Outcome::Rejected(Reject::UnknownCode);
        };
        if slot.stock == 0 {
            return Outcome::Rejected(Reject::SoldOut);
        }
        if credit == 0 {
            return Outcome::Rejected(Reject::NoCredit);
        }
        if credit < slot.price {
            return Outcome::Rejected(Reject::InsufficientCredit {
                missing: slot.price - credit,
            });
        }
        slot.stock -= 1;
        let item = slot.name.clone();
        let change = make_change(credit - slot.price);
        // The `&mut Slot` borrow of `self.slots` ended at its last use above,
        // so touching `self.state` now is fine (NLL; Module 02/07).
        self.state = State::Idle;
        Outcome::Dispensed { item, change }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Coin::*;

    fn machine() -> Machine {
        Machine::new(vec![
            Slot::new("A1", "Chips", 65, 2),
            Slot::new("B2", "Water", 100, 0),
            Slot::new("C3", "Gum", 25, 5),
        ])
    }

    fn sel(code: &str) -> Action {
        Action::Select(code.to_string())
    }

    #[test]
    fn make_change_greedy() {
        assert_eq!(make_change(0), vec![]);
        assert_eq!(make_change(5), vec![Nickel]);
        assert_eq!(make_change(40), vec![Quarter, Dime, Nickel]);
        assert_eq!(make_change(60), vec![Quarter, Quarter, Dime]);
        assert_eq!(make_change(135), vec![Quarter, Quarter, Quarter, Quarter, Quarter, Dime]);
    }

    #[test]
    fn insert_accumulates_credit() {
        let mut m = machine();
        assert_eq!(m.handle(Action::Insert(Quarter)), Outcome::Accepted { credit: 25 });
        assert_eq!(m.handle(Action::Insert(Dime)), Outcome::Accepted { credit: 35 });
        assert_eq!(m.state(), State::HasCredit { cents: 35 });
        assert_eq!(m.credit(), 35);
    }

    #[test]
    fn buy_with_change() {
        let mut m = machine();
        m.handle(Action::Insert(Dollar));
        assert_eq!(
            m.handle(sel("A1")),
            Outcome::Dispensed {
                item: "Chips".into(),
                change: vec![Quarter, Dime],
            }
        );
        assert_eq!(m.state(), State::Idle);
        assert_eq!(m.stock("A1"), Some(1));
    }

    #[test]
    fn exact_payment_no_change() {
        let mut m = machine();
        m.handle(Action::Insert(Quarter));
        assert_eq!(
            m.handle(sel("C3")),
            Outcome::Dispensed { item: "Gum".into(), change: vec![] }
        );
        assert_eq!(m.stock("C3"), Some(4));
    }

    #[test]
    fn select_rejections_in_order() {
        let mut m = machine();
        assert_eq!(m.handle(sel("Z9")), Outcome::Rejected(Reject::UnknownCode));
        assert_eq!(m.handle(sel("B2")), Outcome::Rejected(Reject::SoldOut));
        assert_eq!(m.handle(sel("A1")), Outcome::Rejected(Reject::NoCredit));
        m.handle(Action::Insert(Quarter));
        assert_eq!(
            m.handle(sel("A1")),
            Outcome::Rejected(Reject::InsufficientCredit { missing: 40 })
        );
        // a failed selection keeps the credit
        assert_eq!(m.credit(), 25);
        assert_eq!(m.handle(sel("B2")), Outcome::Rejected(Reject::SoldOut));
        assert_eq!(m.credit(), 25);
    }

    #[test]
    fn sells_out() {
        let mut m = machine();
        for _ in 0..2 {
            m.handle(Action::Insert(Dollar));
            assert!(matches!(m.handle(sel("A1")), Outcome::Dispensed { .. }));
        }
        m.handle(Action::Insert(Dollar));
        assert_eq!(m.handle(sel("A1")), Outcome::Rejected(Reject::SoldOut));
        assert_eq!(m.stock("A1"), Some(0));
        assert_eq!(m.stock("nope"), None);
    }

    #[test]
    fn cancel_refunds() {
        let mut m = machine();
        assert_eq!(m.handle(Action::Cancel), Outcome::Rejected(Reject::NoCredit));
        m.handle(Action::Insert(Dollar));
        m.handle(Action::Insert(Nickel));
        assert_eq!(
            m.handle(Action::Cancel),
            Outcome::Refunded(vec![Quarter, Quarter, Quarter, Quarter, Nickel])
        );
        assert_eq!(m.state(), State::Idle);
    }

    #[test]
    fn service_mode() {
        let mut m = machine();
        m.handle(Action::Insert(Dime));
        assert_eq!(m.handle(Action::Service { on: false }), Outcome::Refunded(vec![Dime]));
        assert_eq!(m.state(), State::OutOfService);
        assert_eq!(m.handle(Action::Insert(Quarter)), Outcome::Refunded(vec![Quarter]));
        assert_eq!(m.handle(sel("C3")), Outcome::Rejected(Reject::OutOfService));
        assert_eq!(m.handle(Action::Cancel), Outcome::Rejected(Reject::OutOfService));
        assert_eq!(m.credit(), 0);
        assert_eq!(m.handle(Action::Service { on: false }), Outcome::Refunded(vec![]));
        assert_eq!(m.handle(Action::Service { on: true }), Outcome::Refunded(vec![]));
        assert_eq!(m.state(), State::Idle);
        assert_eq!(m.handle(Action::Service { on: true }), Outcome::Refunded(vec![]));
        assert_eq!(m.state(), State::Idle);
    }

    #[test]
    fn unknown_code_checked_before_out_of_stock_even_with_credit() {
        let mut m = machine();
        m.handle(Action::Insert(Dollar));
        assert_eq!(m.handle(sel("Q0")), Outcome::Rejected(Reject::UnknownCode));
        assert_eq!(m.credit(), 100);
    }
}
