//! b08 — E0277: the future of an `async fn` in a trait is not known to be `Send`.
//!
//! **Why it fails:** `async fn fetch(&self, ..)` in a trait means "returns *some* future".
//! Inside a generic function, `T::fetch`'s future type is opaque, and nothing promises it is
//! `Send`, so it can't be handed to a multi-threaded spawner. (An impl's future might hold an
//! `Rc` across an await.)
//!
//! **Fix:** write the trait method in its desugared form with the bound you need:
//! `fn fetch(&self, id: u32) -> impl Future<Output = String> + Send;`. Implementations may still
//! use `async fn`, and the compiler checks that their futures are `Send`. This is the fix the
//! `async_fn_in_trait` lint suggests. (Return-type notation, `T: Fetch<fetch(..): Send>`, lets
//! the *caller* add the bound instead, but is not stable yet.)

use std::future::Future;

fn require_send<F: Future + Send>(f: F) -> F {
    f
}

pub trait Fetch {
    fn fetch(&self, id: u32) -> impl Future<Output = String> + Send;
}

pub struct Db;

impl Fetch for Db {
    async fn fetch(&self, id: u32) -> String {
        format!("row {id}")
    }
}

pub async fn fetch_all<T: Fetch + Sync>(source: &T, ids: &[u32]) -> Vec<String> {
    let mut out = Vec::new();
    for &id in ids {
        out.push(require_send(source.fetch(id)).await);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn fetches() {
        let v = super::super::drive(super::fetch_all(&super::Db, &[1, 2]));
        assert_eq!(v, ["row 1", "row 2"]);
    }
}
