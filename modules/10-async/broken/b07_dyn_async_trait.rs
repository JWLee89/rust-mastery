// Make it compile: store heterogeneous handlers as trait objects.
// Run: rustc --edition 2024 --crate-type lib broken/b07_dyn_async_trait.rs
// Expected error: E0038 (the trait `Handler` is not dyn compatible ... because method `handle`
// is `async`). An `async fn` desugars to `-> impl Future`, an anonymous return type that is
// different (and differently sized) for every impl, so there is no single vtable signature.
// Goal: make the trait dyn compatible by returning `Pin<Box<dyn Future<Output = String> + Send + '_>>`
// (what the `async-trait` crate generates). What does each call now cost?

pub trait Handler {
    async fn handle(&self, req: &str) -> String;
}

pub struct Echo;

impl Handler for Echo {
    async fn handle(&self, req: &str) -> String {
        req.to_owned()
    }
}

pub fn handlers() -> Vec<Box<dyn Handler>> {
    vec![Box::new(Echo)]
}
