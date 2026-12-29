//! # ex15 — Exterior mutability first: replacing `Rc<RefCell<_>>` everywhere
//!
//! **Difficulty:** ★★★ (refactor-to-idiomatic)
//!
//! **Goal:** the original bank looked like code translated from Java:
//!
//! ```text
//! struct Bank { accounts: Vec<Rc<RefCell<Account>>> }
//! fn transfer(from: Rc<RefCell<Account>>, to: Rc<RefCell<Account>>, amt: u64) {
//!     from.borrow_mut().balance -= amt;    // panics at runtime if from == to:
//!     to.borrow_mut().balance += amt;      //   "already mutably borrowed"
//! }
//! ```
//!
//! Every handle could mutate any account at any time, and aliasing bugs became runtime panics.
//! Rewrite it the Rust way: **one owner** (`Bank`) holds accounts in a map keyed by a `Copy` id;
//! callers hold ids (not pointers); mutation goes through `&mut Bank`, so the borrow checker
//! proves at compile time that nothing else is looking.
//!
//! Part 2 shows where interior mutability *is* right: a memoizing cache whose `get(&self)` is
//! logically read-only but updates a cache and hit counter internally (`RefCell` + `Cell`).
//!
//! **Concepts:** ids/handles instead of shared pointers (arena-style ownership),
//! `HashMap::get_disjoint_mut` (stable since 1.86) for two `&mut` into one map, `checked_*`
//! arithmetic for money, validating everything *before* mutating anything (atomicity),
//! `Cell<u64>` for `Copy` counters, never holding a `RefCell` borrow across a call that might
//! re-borrow.
//!
//! **Hints (progressive):**
//! 1. `Bank { accounts: HashMap<AccountId, Account>, next_id: u32 }`.
//! 2. `transfer`: reject `from == to` first (`SameAccount`); `get_disjoint_mut` *panics* on
//!    duplicate keys. Then `let [src, dst] = self.accounts.get_disjoint_mut([&from, &to]);` gives
//!    two `Option<&mut Account>`. Report the first missing id (check `from` first).
//! 3. Compute *both* new balances with `checked_sub` / `checked_add` before writing either.
//! 4. `Fib::get`: look up in the cache in one statement (`self.memo.borrow().get(&n).copied()`),
//!    release the borrow, recurse, then insert in another statement. Holding `borrow_mut()` across
//!    the recursive call would panic with "already borrowed".
//!
//! **Run:** `cargo test -p m14-exercises ex15`

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AccountId(u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub owner: String,
    pub balance: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferError {
    SameAccount,
    UnknownAccount(AccountId),
    InsufficientFunds { available: u64, requested: u64 },
    Overflow,
}

#[derive(Debug, Default)]
pub struct Bank {
    accounts: HashMap<AccountId, Account>,
    next_id: u32,
}

impl Bank {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self, owner: impl Into<String>, initial: u64) -> AccountId {
        let id = AccountId(self.next_id);
        self.next_id += 1;
        self.accounts.insert(
            id,
            Account {
                owner: owner.into(),
                balance: initial,
            },
        );
        id
    }

    pub fn balance(&self, id: AccountId) -> Option<u64> {
        self.accounts.get(&id).map(|a| a.balance)
    }

    pub fn account(&self, id: AccountId) -> Option<&Account> {
        self.accounts.get(&id)
    }

    pub fn total(&self) -> u128 {
        // u128: the sum of many u64 balances can exceed u64.
        self.accounts.values().map(|a| u128::from(a.balance)).sum()
    }

    /// All-or-nothing: on any error, no balance has changed.
    pub fn transfer(
        &mut self,
        from: AccountId,
        to: AccountId,
        amount: u64,
    ) -> Result<(), TransferError> {
        if from == to {
            return Err(TransferError::SameAccount);
        }
        // Two disjoint &mut into the same map, checked at runtime (cheap: compares the keys).
        let [src, dst] = self.accounts.get_disjoint_mut([&from, &to]);
        let src = src.ok_or(TransferError::UnknownAccount(from))?;
        let dst = dst.ok_or(TransferError::UnknownAccount(to))?;

        let new_src = src
            .balance
            .checked_sub(amount)
            .ok_or(TransferError::InsufficientFunds {
                available: src.balance,
                requested: amount,
            })?;
        let new_dst = dst
            .balance
            .checked_add(amount)
            .ok_or(TransferError::Overflow)?;
        // Only now mutate: both values are known-good.
        src.balance = new_src;
        dst.balance = new_dst;
        Ok(())
    }
}

/// Part 2: legitimate interior mutability. `get(&self)` means callers can share one `&Fib`
/// (e.g. pass it to several helpers) without threading `&mut` through everything; the mutation is
/// an invisible implementation detail (a cache). Not `Sync`: use `Mutex`/`OnceLock` for threads.
#[derive(Debug, Default)]
pub struct Fib {
    memo: RefCell<HashMap<u64, u128>>,
    hits: Cell<u64>,
}

impl Fib {
    pub fn new() -> Self {
        Self::default()
    }

    /// fib(0) = 0, fib(1) = 1. Panics on overflow above fib(186) (u128) via checked_add.
    pub fn get(&self, n: u64) -> u128 {
        if n < 2 {
            return u128::from(n);
        }
        // Borrow, copy out, release, all in one statement.
        if let Some(v) = self.memo.borrow().get(&n).copied() {
            self.hits.set(self.hits.get() + 1); // Cell: no borrow at all, just get/set a Copy value
            return v;
        }
        let v = self
            .get(n - 1)
            .checked_add(self.get(n - 2))
            .expect("fib overflowed u128");
        self.memo.borrow_mut().insert(n, v);
        v
    }

    pub fn hits(&self) -> u64 {
        self.hits.get()
    }

    pub fn cached(&self) -> usize {
        self.memo.borrow().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_balance() {
        let mut bank = Bank::new();
        let a = bank.open("ann", 100);
        let b = bank.open(String::from("bob"), 5);
        assert_ne!(a, b);
        assert_eq!(bank.balance(a), Some(100));
        assert_eq!(bank.account(b).unwrap().owner, "bob");
        assert_eq!(bank.total(), 105);
    }

    #[test]
    fn transfer_moves_money() {
        let mut bank = Bank::new();
        let a = bank.open("ann", 100);
        let b = bank.open("bob", 5);
        bank.transfer(a, b, 30).unwrap();
        assert_eq!((bank.balance(a), bank.balance(b)), (Some(70), Some(35)));
        bank.transfer(a, b, 70).unwrap();
        assert_eq!(bank.balance(a), Some(0));
        bank.transfer(a, b, 0).unwrap();
        assert_eq!(bank.total(), 105);
    }

    #[test]
    fn same_account_is_an_error_not_a_panic() {
        let mut bank = Bank::new();
        let a = bank.open("ann", 10);
        assert_eq!(bank.transfer(a, a, 1), Err(TransferError::SameAccount));
        assert_eq!(bank.balance(a), Some(10));
    }

    #[test]
    fn unknown_accounts() {
        let mut bank = Bank::new();
        let a = bank.open("ann", 10);
        let ghost = AccountId(999);
        let ghost2 = AccountId(1000);
        assert_eq!(
            bank.transfer(ghost, a, 1),
            Err(TransferError::UnknownAccount(ghost))
        );
        assert_eq!(
            bank.transfer(a, ghost, 1),
            Err(TransferError::UnknownAccount(ghost))
        );
        assert_eq!(
            bank.transfer(ghost, ghost2, 1),
            Err(TransferError::UnknownAccount(ghost)),
            "report `from` first"
        );
        assert_eq!(bank.balance(a), Some(10));
        assert_eq!(bank.balance(ghost), None);
    }

    #[test]
    fn failures_leave_balances_untouched() {
        let mut bank = Bank::new();
        let a = bank.open("ann", 10);
        let rich = bank.open("rich", u64::MAX);
        assert_eq!(
            bank.transfer(a, rich, 11),
            Err(TransferError::InsufficientFunds {
                available: 10,
                requested: 11
            })
        );
        assert_eq!(bank.transfer(a, rich, 1), Err(TransferError::Overflow));
        assert_eq!(
            bank.balance(a),
            Some(10),
            "src must not be debited when dst overflows"
        );
        assert_eq!(bank.balance(rich), Some(u64::MAX));
        assert_eq!(bank.total(), u128::from(u64::MAX) + 10);
    }

    #[test]
    fn fib_values() {
        let f = Fib::new();
        let first: Vec<u128> = (0..10).map(|n| f.get(n)).collect();
        assert_eq!(first, [0, 1, 1, 2, 3, 5, 8, 13, 21, 34]);
        assert_eq!(f.get(90), 2_880_067_194_370_816_120);
        assert_eq!(
            f.get(186),
            332_825_110_087_067_562_321_196_029_789_634_457_848
        );
    }

    #[test]
    fn fib_memoizes_through_shared_reference() {
        let f = Fib::new();
        let shared: &Fib = &f;
        assert_eq!(shared.get(30), 832_040);
        assert_eq!(f.cached(), 29, "entries for 2..=30");
        let hits_before = f.hits();
        assert_eq!(shared.get(30), 832_040);
        assert_eq!(
            f.hits(),
            hits_before + 1,
            "second call is a single cache hit"
        );
    }
}
