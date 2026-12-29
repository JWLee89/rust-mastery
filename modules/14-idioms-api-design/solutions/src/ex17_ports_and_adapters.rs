//! # ex17 — Ports & adapters: a testable URL shortener core
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** write the *core* of a URL shortener with every side effect behind a trait, so the
//! logic is fully testable with fakes: time (`Clock`), code generation (`CodeGen`) and storage
//! (`LinkStore`). The core is generic over all three (static dispatch).
//!
//! ```text
//!                +------------------------------------+
//!   HTTP / CLI ->|  Shortener<S, C, G>  (pure logic)  |
//!   (adapters)   |   shorten / resolve / stats        |
//!                +----+-----------+-----------+-------+
//!                     | LinkStore | Clock     | CodeGen      <- ports (traits)
//!                +----v----+ +----v------+ +--v-----------+
//!                | MemStore| |SystemClock| |SequentialGen |  <- production adapters
//!                +---------+ +-----------+ +--------------+
//!                 (tests use FakeClock / ScriptedGen instead)
//! ```
//!
//! **Behaviour:**
//! * `shorten(url)`: url must start with `http://` or `https://` and have something after it,
//!   else `ShortenError::InvalidUrl`. Ask `CodeGen` for a code and `put` it; if the store says
//!   `StoreError::Duplicate`, try a new code, at most **3 attempts** total, then
//!   `ShortenError::Exhausted`. Other store errors map to `ShortenError::Store`. The `Link` records
//!   `created_at = clock.now()`, `hits = 0`.
//! * `resolve(code)`: unknown -> `ResolveError::NotFound`; if a TTL is set and
//!   `now >= created_at + ttl` -> `ResolveError::Expired`; else increment `hits` (persist via
//!   `store.update`) and return the URL.
//! * `with_ttl(self, secs)` is a consuming builder-style setter.
//!
//! **Adapters to implement:** `SystemClock` (seconds since UNIX epoch), `SequentialGen` (base-62
//! encoding of a counter starting at 1: `1 -> "1"`, `61 -> "Z"`, `62 -> "10"`), `MemStore`
//! (`HashMap<String, Link>`).
//!
//! **Concepts:** traits as ports, generic DI, blanket `impl<T: Clock + ?Sized> Clock for &T` so
//! tests keep a handle to a fake they lent out, `Cell` inside a fake for `&self` mutation, retry
//! loops with bounded attempts, error enums per operation (shorten vs resolve fail differently).
//!
//! **Hints (progressive):**
//! 1. The blanket `&T` impls are already written for you; they let a test do
//!    `let clock = FakeClock::new(100); let s = Shortener::new(MemStore::default(), &clock, gen);`
//!    and later `clock.advance(60)`.
//! 2. Retry: `for _ in 0..MAX_ATTEMPTS { let code = self.codegen.next_code(); match self.store.put(..)
//!    { Ok(()) => return Ok(code), Err(StoreError::Duplicate) => continue, Err(e) => return
//!    Err(ShortenError::Store(e)) } }`. The `Link` must be built per attempt (or cloned).
//! 3. Base-62 digits: `0-9`, `a-z`, `A-Z`. Build digits in reverse, then reverse the String.
//! 4. Expiry with `checked_add`/`saturating_add` so a huge TTL can't overflow.
//!
//! **Run:** `cargo test -p m14-exercises ex17`

use std::cell::Cell;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

// ------------------------------------------------------------------ ports

pub trait Clock {
    /// Seconds since the UNIX epoch.
    fn now(&self) -> u64;
}

pub trait CodeGen {
    fn next_code(&mut self) -> String;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub url: String,
    pub created_at: u64,
    pub hits: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    Duplicate,
    NotFound,
    Unavailable,
}

pub trait LinkStore {
    /// Insert a new code. Must fail with `Duplicate` if the code exists (never overwrite).
    fn put(&mut self, code: &str, link: Link) -> Result<(), StoreError>;
    fn get(&self, code: &str) -> Result<Option<Link>, StoreError>;
    /// Replace an existing link; `NotFound` if absent.
    fn update(&mut self, code: &str, link: Link) -> Result<(), StoreError>;
}

// Blanket impls: a `&FakeClock` is a Clock, a `&mut MemStore` is a LinkStore, etc. This lets
// callers lend a dependency while keeping ownership (and inspect it afterwards in tests).
impl<T: Clock + ?Sized> Clock for &T {
    fn now(&self) -> u64 {
        (**self).now()
    }
}

impl<T: CodeGen + ?Sized> CodeGen for &mut T {
    fn next_code(&mut self) -> String {
        (**self).next_code()
    }
}

impl<T: LinkStore + ?Sized> LinkStore for &mut T {
    fn put(&mut self, code: &str, link: Link) -> Result<(), StoreError> {
        (**self).put(code, link)
    }
    fn get(&self, code: &str) -> Result<Option<Link>, StoreError> {
        (**self).get(code)
    }
    fn update(&mut self, code: &str, link: Link) -> Result<(), StoreError> {
        (**self).update(code, link)
    }
}

// ------------------------------------------------------------------ adapters

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()) // a clock before 1970 is a misconfigured host: clamp
    }
}

#[derive(Debug, Clone, Default)]
pub struct SequentialGen {
    counter: u64,
}

const BASE62: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

pub fn base62(mut n: u64) -> String {
    if n == 0 {
        return "0".to_owned();
    }
    let mut digits = Vec::new();
    while n > 0 {
        digits.push(BASE62[(n % 62) as usize]);
        n /= 62;
    }
    digits.reverse();
    // Every byte comes from BASE62, which is ASCII, so this cannot fail.
    String::from_utf8(digits).expect("base62 alphabet is ASCII")
}

impl CodeGen for SequentialGen {
    fn next_code(&mut self) -> String {
        self.counter += 1;
        base62(self.counter)
    }
}

#[derive(Debug, Clone, Default)]
pub struct MemStore {
    links: HashMap<String, Link>,
}

impl MemStore {
    pub fn len(&self) -> usize {
        self.links.len()
    }
    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }
}

impl LinkStore for MemStore {
    fn put(&mut self, code: &str, link: Link) -> Result<(), StoreError> {
        use std::collections::hash_map::Entry;
        // `entry` does one hash lookup for both the existence check and the insert.
        match self.links.entry(code.to_owned()) {
            Entry::Occupied(_) => Err(StoreError::Duplicate),
            Entry::Vacant(v) => {
                v.insert(link);
                Ok(())
            }
        }
    }

    fn get(&self, code: &str) -> Result<Option<Link>, StoreError> {
        Ok(self.links.get(code).cloned())
    }

    fn update(&mut self, code: &str, link: Link) -> Result<(), StoreError> {
        let slot = self.links.get_mut(code).ok_or(StoreError::NotFound)?;
        *slot = link;
        Ok(())
    }
}

// ------------------------------------------------------------------ core

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortenError {
    InvalidUrl(String),
    Exhausted,
    Store(StoreError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveError {
    NotFound,
    Expired,
    Store(StoreError),
}

pub const MAX_ATTEMPTS: usize = 3;

#[derive(Debug)]
pub struct Shortener<S, C, G> {
    store: S,
    clock: C,
    codegen: G,
    ttl_secs: Option<u64>,
}

impl<S: LinkStore, C: Clock, G: CodeGen> Shortener<S, C, G> {
    pub fn new(store: S, clock: C, codegen: G) -> Self {
        Shortener {
            store,
            clock,
            codegen,
            ttl_secs: None,
        }
    }

    pub fn with_ttl(mut self, secs: u64) -> Self {
        self.ttl_secs = Some(secs);
        self
    }

    pub fn shorten(&mut self, url: &str) -> Result<String, ShortenError> {
        let rest = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"));
        if rest.is_none_or(str::is_empty) {
            return Err(ShortenError::InvalidUrl(url.to_owned()));
        }
        let link = Link {
            url: url.to_owned(),
            created_at: self.clock.now(),
            hits: 0,
        };
        for _ in 0..MAX_ATTEMPTS {
            let code = self.codegen.next_code();
            match self.store.put(&code, link.clone()) {
                Ok(()) => return Ok(code),
                Err(StoreError::Duplicate) => {}
                Err(e) => return Err(ShortenError::Store(e)),
            }
        }
        Err(ShortenError::Exhausted)
    }

    pub fn resolve(&mut self, code: &str) -> Result<String, ResolveError> {
        let mut link = self
            .store
            .get(code)
            .map_err(ResolveError::Store)?
            .ok_or(ResolveError::NotFound)?;
        if let Some(ttl) = self.ttl_secs
            && self.clock.now() >= link.created_at.saturating_add(ttl)
        {
            return Err(ResolveError::Expired);
        }
        link.hits += 1;
        let url = link.url.clone();
        self.store.update(code, link).map_err(ResolveError::Store)?;
        Ok(url)
    }

    pub fn stats(&self, code: &str) -> Option<Link> {
        self.store.get(code).ok().flatten()
    }

    pub fn store(&self) -> &S {
        &self.store
    }
}

// ------------------------------------------------------------------ fakes (pub for drills)

/// A clock you control. `Cell` because `Clock::now` takes `&self` and the test needs to
/// `advance` it while the shortener holds a shared reference.
#[derive(Debug, Default)]
pub struct FakeClock {
    now: Cell<u64>,
}

impl FakeClock {
    pub fn new(start: u64) -> Self {
        FakeClock {
            now: Cell::new(start),
        }
    }
    pub fn advance(&self, secs: u64) {
        self.now.set(self.now.get() + secs);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> u64 {
        self.now.get()
    }
}

/// Yields the given codes in order, then panics (a test asking for more is a bug in the test).
#[derive(Debug)]
pub struct ScriptedGen {
    codes: std::vec::IntoIter<String>,
}

impl ScriptedGen {
    pub fn new<I, S>(codes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        ScriptedGen {
            codes: codes
                .into_iter()
                .map(Into::into)
                .collect::<Vec<_>>()
                .into_iter(),
        }
    }
}

impl CodeGen for ScriptedGen {
    fn next_code(&mut self) -> String {
        self.codes.next().expect("ScriptedGen ran out of codes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DownStore;
    impl LinkStore for DownStore {
        fn put(&mut self, _: &str, _: Link) -> Result<(), StoreError> {
            Err(StoreError::Unavailable)
        }
        fn get(&self, _: &str) -> Result<Option<Link>, StoreError> {
            Err(StoreError::Unavailable)
        }
        fn update(&mut self, _: &str, _: Link) -> Result<(), StoreError> {
            Err(StoreError::Unavailable)
        }
    }

    #[test]
    fn base62_encoding() {
        let cases = [
            (0, "0"),
            (1, "1"),
            (10, "a"),
            (35, "z"),
            (36, "A"),
            (61, "Z"),
            (62, "10"),
            (3843, "ZZ"),
            (3844, "100"),
        ];
        for (n, want) in cases {
            assert_eq!(base62(n), want, "n = {n}");
        }
        assert_eq!(base62(u64::MAX), "lYGhA16ahyf");
    }

    #[test]
    fn sequential_gen_starts_at_one() {
        let mut g = SequentialGen::default();
        let codes: Vec<String> = (0..3).map(|_| g.next_code()).collect();
        assert_eq!(codes, ["1", "2", "3"]);
    }

    #[test]
    fn system_clock_is_after_2020() {
        assert!(SystemClock.now() > 1_577_836_800);
    }

    #[test]
    fn mem_store_never_overwrites_on_put() {
        let mut s = MemStore::default();
        let link = |u: &str| Link {
            url: u.into(),
            created_at: 0,
            hits: 0,
        };
        assert_eq!(s.put("a", link("x")), Ok(()));
        assert_eq!(s.put("a", link("y")), Err(StoreError::Duplicate));
        assert_eq!(s.get("a").unwrap().unwrap().url, "x");
        assert_eq!(s.update("zz", link("q")), Err(StoreError::NotFound));
        assert_eq!(s.len(), 1);
        assert!(!s.is_empty());
    }

    #[test]
    fn shorten_and_resolve_counts_hits() {
        let clock = FakeClock::new(1_000);
        let mut s = Shortener::new(MemStore::default(), &clock, SequentialGen::default());
        let code = s.shorten("https://rust-lang.org").unwrap();
        assert_eq!(code, "1");
        assert_eq!(s.resolve(&code), Ok("https://rust-lang.org".to_string()));
        assert_eq!(s.resolve(&code), Ok("https://rust-lang.org".to_string()));
        let stats = s.stats(&code).unwrap();
        assert_eq!((stats.created_at, stats.hits), (1_000, 2));
        assert_eq!(s.resolve("nope"), Err(ResolveError::NotFound));
        assert_eq!(s.stats("nope"), None);
    }

    #[test]
    fn rejects_bad_urls() {
        let mut s = Shortener::new(MemStore::default(), SystemClock, SequentialGen::default());
        for bad in ["", "rust-lang.org", "ftp://x", "https://", "http://"] {
            assert_eq!(
                s.shorten(bad),
                Err(ShortenError::InvalidUrl(bad.into())),
                "{bad:?}"
            );
        }
        assert!(s.store().is_empty(), "nothing stored for invalid urls");
    }

    #[test]
    fn retries_on_collision_then_succeeds() {
        let mut store = MemStore::default();
        store
            .put(
                "taken",
                Link {
                    url: "http://old".into(),
                    created_at: 0,
                    hits: 0,
                },
            )
            .unwrap();
        let mut codes = ScriptedGen::new(["taken", "taken", "fresh"]);
        let mut s = Shortener::new(&mut store, SystemClock, &mut codes);
        assert_eq!(s.shorten("http://new"), Ok("fresh".to_string()));
        // `s` is not used again, so (NLL) its borrows of `store` and `codes` end here.
        assert_eq!(
            store.get("taken").unwrap().unwrap().url,
            "http://old",
            "never overwritten"
        );
        assert_eq!(store.len(), 2);
    }

    #[test]
    fn gives_up_after_three_collisions() {
        let mut store = MemStore::default();
        store
            .put(
                "x",
                Link {
                    url: "http://old".into(),
                    created_at: 0,
                    hits: 0,
                },
            )
            .unwrap();
        // A 4th code exists but must not be requested.
        let mut s = Shortener::new(
            store,
            SystemClock,
            ScriptedGen::new(["x", "x", "x", "never"]),
        );
        assert_eq!(s.shorten("http://new"), Err(ShortenError::Exhausted));
        assert_eq!(s.store().len(), 1);
    }

    #[test]
    fn store_failures_are_reported() {
        let mut s = Shortener::new(DownStore, SystemClock, SequentialGen::default());
        assert_eq!(
            s.shorten("http://a.b"),
            Err(ShortenError::Store(StoreError::Unavailable))
        );
        assert_eq!(
            s.resolve("1"),
            Err(ResolveError::Store(StoreError::Unavailable))
        );
    }

    #[test]
    fn ttl_expiry_with_fake_clock() {
        let clock = FakeClock::new(500);
        let mut s =
            Shortener::new(MemStore::default(), &clock, SequentialGen::default()).with_ttl(60);
        let code = s.shorten("https://a.io").unwrap();
        clock.advance(59);
        assert!(s.resolve(&code).is_ok());
        clock.advance(1);
        assert_eq!(
            s.resolve(&code),
            Err(ResolveError::Expired),
            "expires at created_at + ttl"
        );
        assert_eq!(
            s.stats(&code).unwrap().hits,
            1,
            "expired resolves don't count"
        );
    }

    #[test]
    fn huge_ttl_does_not_overflow() {
        let clock = FakeClock::new(u64::MAX - 10);
        let mut s = Shortener::new(MemStore::default(), &clock, SequentialGen::default())
            .with_ttl(u64::MAX);
        let code = s.shorten("https://a.io").unwrap();
        clock.advance(5);
        assert!(s.resolve(&code).is_ok());
    }
}
