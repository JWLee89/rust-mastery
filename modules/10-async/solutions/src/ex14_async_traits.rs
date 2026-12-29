//! # ex14 — `async fn` in traits, `Send` bounds, dyn-compatible async traits, async closures
//!
//! **Difficulty:** ★★★
//!
//! **Goal:**
//! 1. Implement the `KvStore` trait (written in the desugared `-> impl Future + Send` form, the
//!    fix the `async_fn_in_trait` lint suggests for public traits) for `MemStore`, using plain
//!    `async fn` in the impl (allowed: an `async fn` satisfies `-> impl Future` if its future is
//!    `Send`).
//! 2. Write `copy_keys`, generic over any `KvStore`, and prove its future is `Send`.
//! 3. Implement `DynKvStore` (boxed-future form, usable as `dyn DynKvStore`) for `MemStore` and
//!    write `first_hit` over a slice of trait objects.
//! 4. Write `retry` taking an async closure (`AsyncFnMut`, stable since 1.85).
//!
//! **Concepts:** AFIT (stable 1.75) and why `async fn` in a public trait can't promise `Send`,
//! RPITIT, dyn compatibility (`async fn` methods make a trait non-dyn-compatible), the
//! `Pin<Box<dyn Future + Send + 'a>>` pattern (what the `async-trait` crate generates), async
//! closures that borrow their captures across `.await`.
//!
//! **Hints (progressive):**
//! 1. In `impl KvStore for MemStore`, write `async fn get(&self, key: &str) -> Option<String>`.
//! 2. `DynKvStore::get` body: `Box::pin(async move { self.map.get(key).cloned() })`.
//! 3. `retry`: `for attempt in 0..attempts { match op(attempt).await { ... } }`; remember the last
//!    error. `attempts == 0` should return `Err(None)`.
//!
//! **Run:** `cargo test -p m10-exercises ex14`

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

/// A key-value store with async methods. `+ Send` on each returned future lets generic callers
/// spawn work on multi-threaded runtimes. (With `async fn get(..)` in the trait instead, callers
/// could not require that: see broken/b08.)
pub trait KvStore {
    fn get(&self, key: &str) -> impl Future<Output = Option<String>> + Send;
    fn put(&mut self, key: &str, value: String) -> impl Future<Output = ()> + Send;
}

/// Dyn-compatible variant: returns a boxed, type-erased future (one allocation per call).
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait DynKvStore {
    fn get<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Option<String>>;
}

/// In-memory store.
#[derive(Debug, Default)]
pub struct MemStore {
    map: HashMap<String, String>,
}

impl MemStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl KvStore for MemStore {
    // `async fn` in the impl is fine: its future captures `&MemStore` and `&str`, both `Send`.
    async fn get(&self, key: &str) -> Option<String> {
        self.map.get(key).cloned()
    }

    async fn put(&mut self, key: &str, value: String) {
        self.map.insert(key.to_owned(), value);
    }
}

impl DynKvStore for MemStore {
    fn get<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move { self.map.get(key).cloned() })
    }
}

/// Copies `keys` from `src` to `dst`; returns how many keys existed in `src`.
pub async fn copy_keys<S: KvStore + Sync>(src: &S, dst: &mut S, keys: &[&str]) -> usize {
    let mut copied = 0;
    for key in keys {
        if let Some(v) = src.get(key).await {
            dst.put(key, v).await;
            copied += 1;
        }
    }
    copied
}

/// Asks each store in order; returns the first value found.
pub async fn first_hit(stores: &[Box<dyn DynKvStore + Send + Sync>], key: &str) -> Option<String> {
    for store in stores {
        if let Some(v) = store.get(key).await {
            return Some(v);
        }
    }
    None
}

/// Calls `op(attempt)` up to `attempts` times until it returns `Ok`. On total failure returns the
/// last error (`Err(None)` if `attempts == 0`).
///
/// `AsyncFnMut` lets `op` mutate its captures and *borrow them across its own `.await`s*, which
/// the old `FnMut() -> Fut` pattern cannot express (the returned future couldn't borrow from the
/// closure).
pub async fn retry<T, E>(
    attempts: usize,
    mut op: impl AsyncFnMut(usize) -> Result<T, E>,
) -> Result<T, Option<E>> {
    let mut last_err = None;
    for attempt in 0..attempts {
        match op(attempt).await {
            Ok(v) => return Ok(v),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    fn drive<F: Future>(fut: F) -> F::Output {
        let mut fut = pin!(fut);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }

    fn assert_send<T: Send>(_: &T) {}

    fn store(pairs: &[(&str, &str)]) -> MemStore {
        let mut s = MemStore::new();
        for (k, v) in pairs {
            drive(KvStore::put(&mut s, k, v.to_string()));
        }
        s
    }

    #[test]
    fn get_and_put() {
        let mut s = MemStore::new();
        assert_eq!(drive(KvStore::get(&s, "a")), None);
        drive(KvStore::put(&mut s, "a", "1".into()));
        assert_eq!(drive(KvStore::get(&s, "a")), Some("1".into()));
    }

    #[test]
    fn copy_keys_copies_only_existing() {
        let src = store(&[("a", "1"), ("b", "2")]);
        let mut dst = MemStore::new();
        let n = drive(copy_keys(&src, &mut dst, &["a", "zzz", "b"]));
        assert_eq!(n, 2);
        assert_eq!(drive(KvStore::get(&dst, "b")), Some("2".into()));
        assert_eq!(drive(KvStore::get(&dst, "zzz")), None);
    }

    #[test]
    fn generic_future_is_send() {
        let src = store(&[]);
        let mut dst = MemStore::new();
        let fut = copy_keys(&src, &mut dst, &[]);
        assert_send(&fut); // would fail to COMPILE if KvStore futures weren't `Send`
        assert_eq!(drive(fut), 0);
    }

    #[test]
    fn dyn_stores_first_hit() {
        let stores: Vec<Box<dyn DynKvStore + Send + Sync>> = vec![
            Box::new(store(&[("x", "from-1")])),
            Box::new(store(&[("x", "from-2"), ("y", "only-2")])),
        ];
        assert_eq!(drive(first_hit(&stores, "x")), Some("from-1".into()));
        assert_eq!(drive(first_hit(&stores, "y")), Some("only-2".into()));
        assert_eq!(drive(first_hit(&stores, "nope")), None);
        assert_eq!(drive(first_hit(&[], "x")), None);
    }

    #[test]
    fn retry_succeeds_on_third_attempt_and_closure_mutates_captures() {
        let mut calls = Vec::new();
        let r: Result<&str, Option<String>> = drive(retry(5, async |attempt| {
            calls.push(attempt);
            std::future::ready(()).await;
            if attempt < 2 {
                Err(format!("fail {attempt}"))
            } else {
                Ok("ok")
            }
        }));
        assert_eq!(r, Ok("ok"));
        assert_eq!(calls, [0, 1, 2]);
    }

    #[test]
    fn retry_returns_last_error() {
        let r: Result<(), Option<usize>> = drive(retry(3, async |attempt| Err(attempt * 10)));
        assert_eq!(r, Err(Some(20)));
    }

    #[test]
    fn retry_zero_attempts() {
        let r: Result<(), Option<()>> = drive(retry(0, async |_| Ok(())));
        assert_eq!(r, Err(None));
    }

    #[test]
    fn async_closure_can_borrow_a_store() {
        let s = store(&[("k", "v")]);
        let r: Result<String, Option<()>> =
            drive(retry(1, async |_| KvStore::get(&s, "k").await.ok_or(())));
        assert_eq!(r, Ok("v".into()));
    }
}
