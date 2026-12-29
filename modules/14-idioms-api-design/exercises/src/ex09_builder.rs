//! # ex09 — Builders: an HTTP client config (owned) and a query string (`&mut`)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** design the configuration API for an HTTP client.
//!
//! ```text
//! let cfg = ClientConfig::builder("https://api.example.com/")
//!     .timeout(Duration::from_secs(5))
//!     .max_retries(2)
//!     .header("Accept", "application/json")
//!     .build()?;
//! ```
//!
//! * `ClientConfig` has **private** fields + getters, so it can only exist in a validated state.
//! * `ClientConfigBuilder` is an **owned** (consuming) builder: each setter takes `self` and returns
//!   `Self`, enabling one-expression chains. It is `#[must_use]` so a dangling `builder.timeout(..);`
//!   warns (the value would be dropped).
//! * `build(self) -> Result<ClientConfig, BuildError>` performs all validation in one place.
//!
//! **Defaults:** timeout 30 s, connect timeout 10 s, max retries 3, user agent `"m14-client/0.1"`,
//! follow redirects `true`, no headers.
//!
//! **Validation (in this order):**
//! 1. base URL must start with `http://` or `https://` and have a non-empty host part after it;
//!    a trailing `/` is stripped. Else `InvalidUrl(original)`.
//! 2. `timeout` must be non-zero -> `ZeroTimeout`.
//! 3. `connect_timeout <= timeout` -> else `ConnectTimeoutExceedsTimeout`.
//! 4. `max_retries <= 10` -> else `TooManyRetries(n)`.
//! 5. every header name non-empty and made only of ASCII alphanumerics or `-` ->
//!    else `InvalidHeaderName(name)`.
//!
//! `header(name, value)` **replaces** an existing header with the same name compared
//! case-insensitively (keeping the original position), otherwise appends.
//!
//! Second part: `QueryBuilder` is a **non-consuming** builder (`&mut self -> &mut Self`), which is
//! nicer when you add parameters conditionally or in a loop and want to `build()` more than once.
//!
//! **Concepts:** owned vs `&mut` builders, `impl Into<String>` setters, deferring validation to
//! `build`, `#[must_use]` on builder types, getters returning `&str`/`&[T]`, `Duration`.
//!
//! **Hints (progressive):**
//! 1. Store `Vec<(String, String)>` for headers; `iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(&name))`.
//! 2. URL check: `strip_prefix("https://").or_else(|| s.strip_prefix("http://"))`.
//! 3. `QueryBuilder::build(&self)` joins `k=v` pairs with `&` and prefixes `?` (empty -> `""`).
//!    Don't worry about percent-encoding.
//!
//! **Run:** `cargo test -p m14-exercises ex09`

use std::fmt;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientConfig {
    base_url: String,
    timeout: Duration,
    connect_timeout: Duration,
    max_retries: u32,
    user_agent: String,
    follow_redirects: bool,
    headers: Vec<(String, String)>,
}

impl ClientConfig {
    /// The required argument goes in the constructor, optional ones become setters.
    pub fn builder(base_url: impl Into<String>) -> ClientConfigBuilder {
        todo!()
    }

    pub fn base_url(&self) -> &str {
        todo!()
    }
    pub fn timeout(&self) -> Duration {
        todo!()
    }
    pub fn connect_timeout(&self) -> Duration {
        todo!()
    }
    pub fn max_retries(&self) -> u32 {
        todo!()
    }
    pub fn user_agent(&self) -> &str {
        todo!()
    }
    pub fn follow_redirects(&self) -> bool {
        todo!()
    }
    /// Slice, not `&Vec`: callers can't depend on the container we chose.
    pub fn headers(&self) -> &[(String, String)] {
        todo!()
    }
    /// Case-insensitive header lookup.
    pub fn header(&self, name: &str) -> Option<&str> {
        todo!()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    InvalidUrl(String),
    ZeroTimeout,
    ConnectTimeoutExceedsTimeout,
    TooManyRetries(u32),
    InvalidHeaderName(String),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl std::error::Error for BuildError {}

/// Owned builder. `#[must_use]` because every setter returns a new builder by value.
#[must_use = "builders do nothing until you call .build()"]
#[derive(Debug, Clone)]
pub struct ClientConfigBuilder {
    base_url: String,
    timeout: Duration,
    connect_timeout: Duration,
    max_retries: u32,
    user_agent: String,
    follow_redirects: bool,
    headers: Vec<(String, String)>,
}

impl ClientConfigBuilder {
    pub fn timeout(mut self, d: Duration) -> Self {
        todo!()
    }

    pub fn connect_timeout(mut self, d: Duration) -> Self {
        todo!()
    }

    pub fn max_retries(mut self, n: u32) -> Self {
        todo!()
    }

    pub fn user_agent(mut self, ua: impl Into<String>) -> Self {
        todo!()
    }

    /// A `bool` *setter* is fine: the method name says what the bool means (unlike a positional
    /// bool argument in a multi-arg function).
    pub fn follow_redirects(mut self, yes: bool) -> Self {
        todo!()
    }

    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        todo!()
    }

    /// All validation lives here, so setters stay infallible and chainable.
    pub fn build(self) -> Result<ClientConfig, BuildError> {
        todo!()
    }
}

/// Non-consuming builder: `&mut self -> &mut Self`. Works with conditionals and loops without
/// re-binding, and `build(&self)` can be called repeatedly.
#[derive(Debug, Clone, Default)]
pub struct QueryBuilder {
    params: Vec<(String, String)>,
}

impl QueryBuilder {
    pub fn new() -> Self {
        todo!()
    }

    pub fn param(&mut self, key: impl Into<String>, value: impl ToString) -> &mut Self {
        todo!()
    }

    pub fn build(&self) -> String {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn defaults_and_url_normalization() {
        let c = ClientConfig::builder("https://api.example.com/")
            .build()
            .unwrap();
        assert_eq!(c.base_url(), "https://api.example.com");
        assert_eq!(c.timeout(), secs(30));
        assert_eq!(c.connect_timeout(), secs(10));
        assert_eq!(c.max_retries(), 3);
        assert_eq!(c.user_agent(), "m14-client/0.1");
        assert!(c.follow_redirects());
        assert!(c.headers().is_empty());
    }

    #[test]
    fn full_chain() {
        let ua = String::from("my-app/2.0");
        let c = ClientConfig::builder(String::from("http://localhost:8080"))
            .timeout(secs(5))
            .connect_timeout(secs(1))
            .max_retries(0)
            .user_agent(ua)
            .follow_redirects(false)
            .header("Accept", "application/json")
            .header("X-Trace", String::from("abc"))
            .build()
            .unwrap();
        assert_eq!(c.base_url(), "http://localhost:8080");
        assert_eq!(c.timeout(), secs(5));
        assert_eq!(c.connect_timeout(), secs(1));
        assert_eq!(c.max_retries(), 0);
        assert_eq!(c.user_agent(), "my-app/2.0");
        assert!(!c.follow_redirects());
        assert_eq!(c.header("accept"), Some("application/json"));
        assert_eq!(c.header("x-trace"), Some("abc"));
        assert_eq!(c.header("missing"), None);
    }

    #[test]
    fn header_replaces_case_insensitively_in_place() {
        let c = ClientConfig::builder("https://x.io")
            .header("Accept", "text/html")
            .header("X-A", "1")
            .header("ACCEPT", "application/json")
            .build()
            .unwrap();
        assert_eq!(
            c.headers(),
            [
                ("ACCEPT".to_string(), "application/json".to_string()),
                ("X-A".to_string(), "1".to_string())
            ]
        );
    }

    #[test]
    fn url_errors() {
        for bad in [
            "",
            "api.example.com",
            "ftp://x.io",
            "https://",
            "http:///",
            "https//x.io",
        ] {
            assert_eq!(
                ClientConfig::builder(bad).build(),
                Err(BuildError::InvalidUrl(bad.to_string())),
                "input {bad:?}"
            );
        }
    }

    #[test]
    fn timeout_and_retry_errors() {
        let b = || ClientConfig::builder("https://x.io");
        assert_eq!(
            b().timeout(Duration::ZERO).build(),
            Err(BuildError::ZeroTimeout)
        );
        assert_eq!(
            b().timeout(secs(2)).build(),
            Err(BuildError::ConnectTimeoutExceedsTimeout),
            "default connect timeout (10s) > 2s"
        );
        assert!(b().timeout(secs(10)).build().is_ok(), "equal is allowed");
        assert_eq!(
            b().max_retries(11).build(),
            Err(BuildError::TooManyRetries(11))
        );
        assert!(b().max_retries(10).build().is_ok());
    }

    #[test]
    fn header_name_errors() {
        for bad in ["", "Bad Header", "X:Y", "Ü"] {
            assert_eq!(
                ClientConfig::builder("https://x.io")
                    .header(bad, "v")
                    .build(),
                Err(BuildError::InvalidHeaderName(bad.to_string())),
            );
        }
    }

    #[test]
    fn validation_order_url_first() {
        let r = ClientConfig::builder("nope")
            .timeout(Duration::ZERO)
            .max_retries(99)
            .build();
        assert_eq!(r, Err(BuildError::InvalidUrl("nope".into())));
    }

    #[test]
    fn builder_is_cloneable_for_variants() {
        let base = ClientConfig::builder("https://x.io").max_retries(1);
        let fast = base.clone().timeout(secs(10)).build().unwrap();
        let slow = base.timeout(secs(60)).build().unwrap();
        assert_eq!((fast.max_retries(), slow.max_retries()), (1, 1));
        assert_ne!(fast.timeout(), slow.timeout());
    }

    #[test]
    fn error_display() {
        assert_eq!(
            BuildError::TooManyRetries(12).to_string(),
            "max retries is 10, got 12"
        );
        assert_eq!(
            BuildError::InvalidUrl("x".into()).to_string(),
            "invalid base url \"x\""
        );
    }

    #[test]
    fn query_builder_conditional_and_loop() {
        let mut q = QueryBuilder::new();
        assert_eq!(q.build(), "");
        q.param("page", 2).param("sort", "name");
        let verbose = true;
        if verbose {
            q.param("verbose", true);
        }
        for id in [7, 9] {
            q.param("id", id);
        }
        assert_eq!(q.build(), "?page=2&sort=name&verbose=true&id=7&id=9");
        assert_eq!(q.build(), q.build(), "build(&self) is repeatable");
    }
}
