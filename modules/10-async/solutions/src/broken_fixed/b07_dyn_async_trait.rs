//! b07 — E0038: a trait with an `async fn` is not dyn compatible.
//!
//! **Why it fails:** `async fn handle(..)` desugars to `fn handle(..) -> impl Future<..>`, whose
//! concrete type differs per implementation (and has a different size). A vtable slot needs one
//! fixed signature, so `dyn Handler` cannot exist.
//!
//! **Fix:** return a *type-erased* future: `Pin<Box<dyn Future<Output = String> + Send + 'a>>`.
//! Every impl now has the same return type. Cost per call: one heap allocation for the future
//! plus a dynamic call to poll it. That is what the `async-trait` crate generates for you. Use
//! plain AFIT (static dispatch) when you don't need trait objects.

use std::future::Future;
use std::pin::Pin;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait Handler {
    fn handle<'a>(&'a self, req: &'a str) -> BoxFuture<'a, String>;
}

pub struct Echo;

impl Handler for Echo {
    fn handle<'a>(&'a self, req: &'a str) -> BoxFuture<'a, String> {
        Box::pin(async move { req.to_owned() })
    }
}

pub struct Shout;

impl Handler for Shout {
    fn handle<'a>(&'a self, req: &'a str) -> BoxFuture<'a, String> {
        Box::pin(async move { req.to_uppercase() })
    }
}

pub fn handlers() -> Vec<Box<dyn Handler>> {
    vec![Box::new(Echo), Box::new(Shout)]
}

#[cfg(test)]
mod tests {
    #[test]
    fn dynamic_dispatch() {
        let out: Vec<String> = super::handlers()
            .iter()
            .map(|h| super::super::drive(h.handle("hi")))
            .collect();
        assert_eq!(out, ["hi", "HI"]);
    }
}
