// Make it compile: a generic function spawns `fetch` on a (pretend) multi-threaded runtime.
// Run: rustc --edition 2024 --crate-type lib broken/b08_afit_send_bound.rs
// Expected error: E0277 (`impl Future<Output = String>` cannot be sent between threads safely).
// `async fn` in a trait promises nothing about `Send`, so a generic caller cannot assume the
// future is `Send`. (Once it compiles, note the `async_fn_in_trait` lint: it warns about exactly
// this for public traits.)
// Goal: change the TRAIT so that every implementation's future must be `Send`, keeping
// `async fn` in the impl.

use std::future::Future;

fn require_send<F: Future + Send>(f: F) -> F {
    f
}

pub trait Fetch {
    async fn fetch(&self, id: u32) -> String;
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
