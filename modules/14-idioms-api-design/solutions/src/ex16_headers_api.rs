//! # ex16 — An ergonomic, hard-to-misuse `Headers` map
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** design an HTTP header collection that is pleasant to call and impossible to put into
//! an invalid state:
//!
//! ```text
//! let mut h = Headers::new();
//! h.insert("Content-Type", "text/plain")?;        // &str name: validated at the call
//! h.append(HeaderName::try_from("Set-Cookie")?, "a=1"); // pre-validated name: infallible
//! h.append("set-cookie".parse::<HeaderName>()?, String::from("b=2"));
//! assert_eq!(h.get("content-type"), Some("text/plain"));  // case-insensitive, no allocation
//! let cookies: Vec<&str> = h.get_all("SET-COOKIE").collect();
//! ```
//!
//! * `HeaderName` is a validated newtype (non-empty, ASCII alphanumerics and `-` only), stored
//!   **lower-cased**. Construct via `TryFrom<&str>`, `TryFrom<String>`, `FromStr`.
//! * `insert<N>(&mut self, name: N, value) -> Result<Option<String>, InvalidHeaderName>` where
//!   `N: TryInto<HeaderName, Error = InvalidHeaderName>` accepts `&str` and `String`, validating
//!   at the call. It removes all existing values for that name, appends the new one, and returns
//!   the first removed value. `insert_name(HeaderName, value) -> Option<String>` is the
//!   infallible twin for pre-validated names.
//! * `append(&mut self, name: HeaderName, value)` is infallible because the name is already valid.
//! * Lookups take `impl AsRef<str>` and compare case-insensitively without allocating.
//! * Insertion order is preserved (HTTP cares about order for repeated headers).
//! * `Display` renders `name: value\r\n` lines; `iter()` yields `(&str, &str)`;
//!   `IntoIterator for &Headers`; `Extend<(HeaderName, String)>`; `FromIterator` too.
//!
//! **Concepts:** validated newtypes at API edges, `TryInto` bounds with a fixed `Error` type,
//! fallible vs infallible entry points, `impl AsRef<str>` lookups, `eq_ignore_ascii_case`,
//! `impl Iterator` returns borrowing `self`, `Vec::retain`, `Display` for wire formats.
//!
//! **Hints (progressive):**
//! 1. Store `Vec<(HeaderName, String)>`. For a handful of headers a Vec beats a HashMap (no
//!    hashing, cache-friendly, preserves order) and HTTP requests rarely have more than ~30.
//! 2. Make `insert` generic over `N: TryInto<HeaderName, Error = InvalidHeaderName>`. Implement
//!    `TryFrom<&str>` and `TryFrom<String>` with `Error = InvalidHeaderName`. For `HeaderName`
//!    itself the blanket reflexive impl has `Error = Infallible`, which doesn't match, so
//!    `insert(HeaderName, ..)` won't compile, and that's fine: offer `insert_name(HeaderName, ..)`
//!    (infallible) for pre-validated names.
//! 3. `remove(name) -> usize`: count with `len()` before and after `retain`.
//! 4. `get_all(&self, name: impl AsRef<str>)` must *own* the `name` inside the returned iterator
//!    (move it into the closure), since the caller's temporary may die.
//!
//! **Run:** `cargo test -p m14-exercises ex16`

use std::fmt;
use std::str::FromStr;

/// Invariant: non-empty, `[A-Za-z0-9-]+`, stored lower-case.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeaderName(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidHeaderName(pub String);

impl fmt::Display for InvalidHeaderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid header name {:?}", self.0)
    }
}

impl std::error::Error for InvalidHeaderName {}

fn is_valid(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

impl HeaderName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for HeaderName {
    type Error = InvalidHeaderName;
    fn try_from(mut s: String) -> Result<Self, Self::Error> {
        if !is_valid(&s) {
            return Err(InvalidHeaderName(s));
        }
        s.make_ascii_lowercase(); // in place: reuses the caller's buffer
        Ok(HeaderName(s))
    }
}

impl TryFrom<&str> for HeaderName {
    type Error = InvalidHeaderName;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        if !is_valid(s) {
            return Err(InvalidHeaderName(s.to_owned()));
        }
        Ok(HeaderName(s.to_ascii_lowercase()))
    }
}

impl FromStr for HeaderName {
    type Err = InvalidHeaderName;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        HeaderName::try_from(s)
    }
}

impl AsRef<str> for HeaderName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HeaderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Headers {
    entries: Vec<(HeaderName, String)>,
}

impl Headers {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Fallible entry point for raw names (`&str`, `String`).
    pub fn insert<N>(
        &mut self,
        name: N,
        value: impl Into<String>,
    ) -> Result<Option<String>, InvalidHeaderName>
    where
        N: TryInto<HeaderName, Error = InvalidHeaderName>,
    {
        Ok(self.insert_name(name.try_into()?, value))
    }

    /// Infallible entry point for already-validated names.
    pub fn insert_name(&mut self, name: HeaderName, value: impl Into<String>) -> Option<String> {
        // `retain` can't hand back the removed values; `extract_if` can (one pass, order kept).
        // Exhaust the iterator: dropping an `ExtractIf` early stops removing.
        let mut first_old = None;
        for (_, old) in self.entries.extract_if(.., |(k, _)| *k == name) {
            first_old.get_or_insert(old);
        }
        self.entries.push((name, value.into()));
        first_old
    }

    pub fn append(&mut self, name: HeaderName, value: impl Into<String>) {
        self.entries.push((name, value.into()));
    }

    /// First value for `name`, case-insensitive. Takes `AsRef<str>` so `&str`, `String` and
    /// `HeaderName` all work. No allocation: compare with `eq_ignore_ascii_case`.
    pub fn get(&self, name: impl AsRef<str>) -> Option<&str> {
        let name = name.as_ref();
        self.entries
            .iter()
            .find(|(k, _)| k.0.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// All values for `name`, in insertion order. The iterator *owns* `name` (moved into the
    /// closure), so callers may pass temporaries like `String::from("x")`.
    pub fn get_all<S: AsRef<str>>(&self, name: S) -> impl Iterator<Item = &str> {
        self.entries
            .iter()
            .filter(move |(k, _)| k.0.eq_ignore_ascii_case(name.as_ref()))
            .map(|(_, v)| v.as_str())
    }

    pub fn contains(&self, name: impl AsRef<str>) -> bool {
        self.get(name).is_some()
    }

    /// Remove every value for `name`; returns how many were removed.
    pub fn remove(&mut self, name: impl AsRef<str>) -> usize {
        let name = name.as_ref();
        let before = self.entries.len();
        self.entries
            .retain(|(k, _)| !k.0.eq_ignore_ascii_case(name));
        before - self.entries.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

impl<'a> IntoIterator for &'a Headers {
    type Item = (&'a str, &'a str);
    // A named iterator type is required here (no `impl Trait` in associated types on stable),
    // so we use a `fn` pointer for the mapping closure. Non-capturing closures coerce to it.
    type IntoIter = std::iter::Map<
        std::slice::Iter<'a, (HeaderName, String)>,
        fn(&'a (HeaderName, String)) -> (&'a str, &'a str),
    >;
    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

impl Extend<(HeaderName, String)> for Headers {
    fn extend<I: IntoIterator<Item = (HeaderName, String)>>(&mut self, iter: I) {
        self.entries.extend(iter);
    }
}

impl FromIterator<(HeaderName, String)> for Headers {
    fn from_iter<I: IntoIterator<Item = (HeaderName, String)>>(iter: I) -> Self {
        Headers {
            entries: iter.into_iter().collect(),
        }
    }
}

impl fmt::Display for Headers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (k, v) in self {
            write!(f, "{k}: {v}\r\n")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hn(s: &str) -> HeaderName {
        HeaderName::try_from(s).unwrap()
    }

    #[test]
    fn header_name_validation_and_normalization() {
        assert_eq!(hn("Content-Type").as_str(), "content-type");
        assert_eq!(
            "X-Request-ID".parse::<HeaderName>().unwrap().to_string(),
            "x-request-id"
        );
        let owned = String::from("ACCEPT");
        let ptr = owned.as_ptr();
        let name = HeaderName::try_from(owned).unwrap();
        assert_eq!(
            name.as_str().as_ptr(),
            ptr,
            "TryFrom<String> reuses the buffer"
        );
        for bad in ["", "Bad Name", "x:y", "ünï", "a\r\nb"] {
            assert_eq!(
                HeaderName::try_from(bad),
                Err(InvalidHeaderName(bad.to_string())),
                "{bad:?}"
            );
            assert!(HeaderName::try_from(bad.to_string()).is_err());
        }
        assert_eq!(
            InvalidHeaderName("a b".into()).to_string(),
            "invalid header name \"a b\""
        );
    }

    #[test]
    fn insert_accepts_str_and_string_and_validates() {
        let mut h = Headers::new();
        assert_eq!(h.insert("Content-Type", "text/plain"), Ok(None));
        assert_eq!(h.insert(String::from("X-Id"), String::from("7")), Ok(None));
        assert_eq!(
            h.insert("bad name", "v"),
            Err(InvalidHeaderName("bad name".into()))
        );
        assert_eq!(h.len(), 2);
    }

    #[test]
    fn insert_replaces_all_and_returns_first_old() {
        let mut h = Headers::new();
        h.append(hn("Set-Cookie"), "a=1");
        h.append(hn("X-Other"), "o");
        h.append(hn("set-cookie"), "b=2");
        let old = h.insert("SET-COOKIE", "c=3").unwrap();
        assert_eq!(old.as_deref(), Some("a=1"));
        assert_eq!(h.get_all("set-cookie").collect::<Vec<_>>(), ["c=3"]);
        assert_eq!(
            h.iter().collect::<Vec<_>>(),
            [("x-other", "o"), ("set-cookie", "c=3")]
        );
        assert_eq!(h.insert_name(hn("x-other"), "p"), Some("o".to_string()));
    }

    #[test]
    fn lookups_are_case_insensitive_and_flexible() {
        let mut h = Headers::new();
        h.insert("Accept", "*/*").unwrap();
        assert_eq!(h.get("accept"), Some("*/*"));
        assert_eq!(h.get("ACCEPT"), Some("*/*"));
        assert_eq!(h.get(String::from("Accept")), Some("*/*"));
        assert_eq!(h.get(hn("accept")), Some("*/*"));
        assert_eq!(h.get("missing"), None);
        assert!(h.contains("aCcEpT"));
        assert!(!h.contains("host"));
    }

    #[test]
    fn get_all_preserves_order_and_owns_its_key() {
        let mut h = Headers::new();
        h.append(hn("Via"), "1.1 a");
        h.append(hn("Host"), "x");
        h.append(hn("via"), "1.1 b");
        let vias: Vec<&str> = h.get_all(String::from("VIA")).collect();
        assert_eq!(vias, ["1.1 a", "1.1 b"]);
        assert_eq!(h.get_all("nope").count(), 0);
    }

    #[test]
    fn remove_counts() {
        let mut h = Headers::new();
        h.append(hn("A"), "1");
        h.append(hn("B"), "2");
        h.append(hn("a"), "3");
        assert_eq!(h.remove("A"), 2);
        assert_eq!(h.remove("A"), 0);
        assert_eq!(h.len(), 1);
        assert!(!h.is_empty());
        assert_eq!(h.remove(String::from("b")), 1);
        assert!(h.is_empty());
    }

    #[test]
    fn display_is_wire_format() {
        let mut h = Headers::new();
        h.insert("Host", "example.com").unwrap();
        h.append(hn("Accept"), "*/*");
        assert_eq!(h.to_string(), "host: example.com\r\naccept: */*\r\n");
        assert_eq!(Headers::new().to_string(), "");
    }

    #[test]
    fn collection_traits() {
        let mut h: Headers = [(hn("A"), "1".to_string())].into_iter().collect();
        h.extend([(hn("B"), "2".to_string()), (hn("C"), "3".to_string())]);
        let mut seen = Vec::new();
        for (k, v) in &h {
            seen.push(format!("{k}={v}"));
        }
        assert_eq!(seen, ["a=1", "b=2", "c=3"]);
    }
}
