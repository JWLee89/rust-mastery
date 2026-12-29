// Make it compile: a typestate builder where `send` exists only once a URL is set.
// Run: rustc --edition 2024 --crate-type lib broken/b04_typestate.rs
// Expected error: E0599 (no method named `send` found for struct `Request<NoUrl>`)
// Goal: fix the *caller* (`fetch_home`), not the library: the compile error IS the feature.

use std::marker::PhantomData;

pub struct NoUrl;
pub struct HasUrl;

pub struct Request<S> {
    url: String,
    _state: PhantomData<S>,
}

impl Request<NoUrl> {
    pub fn new() -> Self {
        Request { url: String::new(), _state: PhantomData }
    }
    pub fn url(self, url: &str) -> Request<HasUrl> {
        Request { url: url.to_string(), _state: PhantomData }
    }
}

impl Request<HasUrl> {
    pub fn send(&self) -> String {
        format!("GET {}", self.url)
    }
}

pub fn fetch_home() -> String {
    Request::new().send()
}
