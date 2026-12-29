//! b04 — E0599: calling a method that does not exist *in this state*.
//!
//! **Why it fails:** `send` is defined only in `impl Request<HasUrl>`. `Request::new()` returns
//! `Request<NoUrl>`, a *different type*, so method lookup finds nothing. That is the typestate
//! pattern working as designed: "forgot to set the URL" became a compile error instead of a
//! runtime `Err`.
//!
//! **Fix:** go through the state transition: `.url(..)` consumes `Request<NoUrl>` and returns
//! `Request<HasUrl>`, which has `send`.

use std::marker::PhantomData;

pub struct NoUrl;
pub struct HasUrl;

pub struct Request<S> {
    url: String,
    _state: PhantomData<S>,
}

impl Default for Request<NoUrl> {
    fn default() -> Self {
        Self::new()
    }
}

impl Request<NoUrl> {
    pub fn new() -> Self {
        Request {
            url: String::new(),
            _state: PhantomData,
        }
    }
    pub fn url(self, url: &str) -> Request<HasUrl> {
        Request {
            url: url.to_string(),
            _state: PhantomData,
        }
    }
}

impl Request<HasUrl> {
    pub fn send(&self) -> String {
        format!("GET {}", self.url)
    }
}

pub fn fetch_home() -> String {
    Request::new().url("/").send()
}

#[cfg(test)]
mod tests {
    #[test]
    fn sends() {
        assert_eq!(super::fetch_home(), "GET /");
    }
}
