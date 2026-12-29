//! # ex12 — Typestate: an HTTP request builder that cannot be misused
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** a `RequestBuilder<U, M>` whose type parameters track *what has been set so far*:
//!
//! * `U` is `NoUrl` or `HasUrl` (the URL is stored **inside** the state: `HasUrl(String)`).
//! * `M` is `NoMethod`, `Get` or `Post` (zero-sized markers stored as a field).
//!
//! Rules enforced **at compile time**:
//! * `.url(..)` exists only on `RequestBuilder<NoUrl, M>` (can't set it twice).
//! * `.get()` / `.post()` exist only on `RequestBuilder<U, NoMethod>` (can't set it twice).
//! * `.body(..)` exists only when `M = Post` (GET requests have no body here).
//! * `.header(k, v)` is available in every state.
//! * `.build()` exists only on `RequestBuilder<HasUrl, M>` where `M: Method` (a **sealed**
//!   trait implemented by `Get` and `Post` only, with a `const NAME: &'static str`).
//!
//! `Request::render()` produces `"{METHOD} {url}\n{k}: {v}\n...\n\n{body}"` (see tests).
//!
//! These must NOT compile (checked by doctests):
//!
//! ```compile_fail,E0599
//! use m12_solutions::ex12_typestate_builder::RequestBuilder;
//! let r = RequestBuilder::new().get().build(); // no URL: `build` does not exist yet
//! ```
//!
//! ```compile_fail,E0599
//! use m12_solutions::ex12_typestate_builder::RequestBuilder;
//! let r = RequestBuilder::new().url("http://x").get().body("data"); // GET has no body
//! ```
//!
//! ```compile_fail,E0599
//! use m12_solutions::ex12_typestate_builder::RequestBuilder;
//! let r = RequestBuilder::new().url("http://x").url("http://y"); // URL set twice
//! ```
//!
//! ```compile_fail,E0599
//! use m12_solutions::ex12_typestate_builder::RequestBuilder;
//! let r = RequestBuilder::new().url("http://x").build(); // no method: `NoMethod: Method` fails
//! ```
//!
//! **Concepts:** typestate, state transitions that *consume* `self` and return a different type,
//! storing data in state types instead of `Option` (no `unwrap` in `build`), ZST markers (zero
//! runtime cost), impl blocks specialized per state, sealed traits.
//!
//! **Hints (progressive):**
//! 1. Struct: `pub struct RequestBuilder<U, M> { url: U, method: M, headers: Vec<(String, String)>, body: Option<String> }`.
//! 2. `impl<M> RequestBuilder<NoUrl, M> { fn url(self, u) -> RequestBuilder<HasUrl, M> }`: move
//!    every other field across with `RequestBuilder { url: HasUrl(..), method: self.method, headers: self.headers, body: self.body }`.
//! 3. Sealed trait: `mod sealed { pub trait Sealed {} }` + `pub trait Method: sealed::Sealed { const NAME: &'static str; }`.
//!    Outsiders can see `Method` but can't implement it: they can't name `sealed::Sealed`.
//! 4. `build` lives in `impl<M: Method> RequestBuilder<HasUrl, M>` and reads `M::NAME`.
//!
//! **Run:** `cargo test -p m12-exercises ex12`

/// State: no URL yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoUrl;
/// State: URL set (and stored right here, so `build` needs no `Option::unwrap`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HasUrl(String);
/// State: no method chosen yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoMethod;
/// Method marker: GET.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Get;
/// Method marker: POST.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Post;

mod sealed {
    // A public trait in a private module: nameable inside this crate, unreachable outside it.
    pub trait Sealed {}
    impl Sealed for super::Get {}
    impl Sealed for super::Post {}
}

/// An HTTP method that can be sent. Sealed: only `Get` and `Post` implement it, so we may add
/// methods to this trait later without breaking anyone (no downstream impls can exist).
pub trait Method: sealed::Sealed {
    const NAME: &'static str;
}

impl Method for Get {
    const NAME: &'static str = "GET";
}

impl Method for Post {
    const NAME: &'static str = "POST";
}

/// A request builder in state `<U, M>`.
#[derive(Debug, Clone)]
#[must_use = "a builder does nothing until you call `build`"]
pub struct RequestBuilder<U, M> {
    url: U,
    // Storing the ZST marker as a real field (instead of `PhantomData<M>`) costs nothing and
    // makes "the state is a value" explicit. Use PhantomData when you have no value to store.
    method: M,
    headers: Vec<(String, String)>,
    body: Option<String>,
}

/// A finished request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

impl RequestBuilder<NoUrl, NoMethod> {
    /// The only way in: the initial state.
    pub fn new() -> Self {
        RequestBuilder {
            url: NoUrl,
            method: NoMethod,
            headers: Vec::new(),
            body: None,
        }
    }
}

// `new` takes no arguments, so clippy (new_without_default) asks for `Default` too.
impl Default for RequestBuilder<NoUrl, NoMethod> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> RequestBuilder<NoUrl, M> {
    /// Sets the URL. Consumes the builder and returns it in the `HasUrl` state.
    pub fn url(self, url: impl Into<String>) -> RequestBuilder<HasUrl, M> {
        RequestBuilder {
            url: HasUrl(url.into()),
            method: self.method,
            headers: self.headers,
            body: self.body,
        }
    }
}

impl<U> RequestBuilder<U, NoMethod> {
    pub fn get(self) -> RequestBuilder<U, Get> {
        RequestBuilder {
            url: self.url,
            method: Get,
            headers: self.headers,
            body: self.body,
        }
    }

    pub fn post(self) -> RequestBuilder<U, Post> {
        RequestBuilder {
            url: self.url,
            method: Post,
            headers: self.headers,
            body: self.body,
        }
    }
}

impl<U, M> RequestBuilder<U, M> {
    /// Adds a header. Available in every state; the state type is unchanged.
    pub fn header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((key.into(), value.into()));
        self
    }
}

impl<U> RequestBuilder<U, Post> {
    /// Sets the body (POST only). Calling it again replaces the body.
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }
}

impl<M: Method> RequestBuilder<HasUrl, M> {
    /// Finishes the request. Infallible: every invalid combination was rejected at compile time.
    pub fn build(self) -> Request {
        Request {
            method: M::NAME,
            url: self.url.0,
            headers: self.headers,
            body: self.body,
        }
    }
}

impl Request {
    /// `"{METHOD} {url}\n"`, then one `"{k}: {v}\n"` per header, then, if there is a body,
    /// `"\n{body}"`.
    pub fn render(&self) -> String {
        use std::fmt::Write as _;
        let mut out = format!("{} {}\n", self.method, self.url);
        for (k, v) in &self.headers {
            let _ = writeln!(out, "{k}: {v}");
        }
        if let Some(body) = &self.body {
            out.push('\n');
            out.push_str(body);
        }
        out
    }
}

// Alternative approaches: a runtime builder with `Option<String>` fields and
// `fn build(self) -> Result<Request, BuildError>` is simpler and fine when the rules are
// data-dependent. Typestate pays off when misuse is a *programming* error you want to make
// unrepresentable, at the price of more types and less flexible code (e.g. you cannot store
// builders in different states in one Vec without an enum or a trait object).

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn get_request() {
        let r = RequestBuilder::new()
            .url("https://example.com")
            .get()
            .build();
        assert_eq!(r.method, "GET");
        assert_eq!(r.url, "https://example.com");
        assert_eq!(r.body, None);
        assert_eq!(r.render(), "GET https://example.com\n");
    }

    #[test]
    fn order_of_url_and_method_is_free() {
        let a = RequestBuilder::new().url("u").post().build();
        let b = RequestBuilder::new().post().url("u").build();
        assert_eq!(a, b);
    }

    #[test]
    fn post_with_headers_and_body() {
        let r = RequestBuilder::new()
            .header("Accept", "text/plain")
            .post()
            .body("first")
            .url("http://api/items")
            .header("X-Id", "7")
            .body("hello")
            .build();
        assert_eq!(r.method, "POST");
        assert_eq!(r.body.as_deref(), Some("hello"));
        assert_eq!(
            r.render(),
            "POST http://api/items\nAccept: text/plain\nX-Id: 7\n\nhello"
        );
    }

    #[test]
    fn post_without_body() {
        let r = RequestBuilder::default().url("x").post().build();
        assert_eq!(r.render(), "POST x\n");
    }

    #[test]
    fn method_names_from_sealed_trait() {
        assert_eq!(<Get as Method>::NAME, "GET");
        assert_eq!(<Post as Method>::NAME, "POST");
    }

    #[test]
    fn markers_are_zero_sized() {
        assert_eq!(size_of::<NoUrl>(), 0);
        assert_eq!(size_of::<Get>(), 0);
        // The method state costs nothing: every builder with the same URL state has the same size.
        assert_eq!(
            size_of::<RequestBuilder<NoUrl, NoMethod>>(),
            size_of::<RequestBuilder<NoUrl, Post>>()
        );
        assert_eq!(
            size_of::<RequestBuilder<HasUrl, Get>>(),
            size_of::<RequestBuilder<NoUrl, Get>>() + size_of::<String>()
        );
    }
}
