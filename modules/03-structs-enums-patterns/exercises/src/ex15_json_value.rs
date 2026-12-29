//! # Exercise 15 — A JSON-like `Value` enum with a pretty printer (★★★)
//!
//! **Goal:** model dynamically-typed data with a recursive enum (this is
//! exactly what `serde_json::Value` is), then write accessors, a path lookup,
//! a compact serializer and an indented pretty printer.
//!
//! **Concepts:** recursive enums via `Vec` (a `Vec` is already an indirection,
//! no `Box` needed), `Option<&T>` accessors, `?` on `Option`, `&mut String`
//! accumulators (one allocation instead of many), `char` range patterns for
//! escaping, match guards for empty-vs-non-empty containers.
//!
//! **Output format**
//! * Numbers: if finite, integral and `abs() < 1e15`, print without a decimal
//!   point (`3`, `-0` prints as `0`); other finite numbers use Rust's `{}`
//!   formatting of `f64` (`2.5`, `0.1`); NaN and ±infinity print `null`.
//! * Strings: wrapped in `"`; escape `"` -> `\"`, `\` -> `\\`, newline -> `\n`,
//!   tab -> `\t`, carriage return -> `\r`, any other char below U+0020 ->
//!   `\u00XX` (lowercase hex, 4 digits). Everything else verbatim (UTF-8).
//! * `compact`: no whitespace at all: `{"a":[1,2],"b":null}`.
//! * `pretty`: 2-space indent; one element/member per line; `": "` after keys;
//!   empty array/object print as `[]` / `{}`. Example:
//!
//! ```text
//! {
//!   "name": "ferris",
//!   "tags": [
//!     "crab",
//!     true
//!   ],
//!   "meta": {}
//! }
//! ```
//!
//! **Hints (progressive):**
//! 1. Write `fn write_compact(&self, out: &mut String)` and make `compact`
//!    a 3-line wrapper. Same for pretty with an extra `depth: usize`.
//! 2. `use std::fmt::Write;` lets you `write!(out, "\\u{:04x}", c as u32)` into a
//!    `String` (it returns a `Result` that can't actually fail for `String`).
//! 3. `pointer("/a/0/b")`: split on `/` after stripping the leading `/`; for
//!    each segment, objects look up a key, arrays parse an index.
//!    `""` (empty path) returns the root.
//! 4. Iterate with a separator: `for (i, x) in xs.iter().enumerate() { if i > 0 { out.push(',') } .. }`.
//!
//! **Run:** `cargo test -p m03-exercises ex15`

use std::fmt::Write;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    /// Insertion-ordered members (a real implementation might use a map).
    Object(Vec<(String, Value)>),
}

impl Value {
    /// `"null" | "bool" | "number" | "string" | "array" | "object"`.
    pub fn type_name(&self) -> &'static str {
        todo!()
    }

    pub fn as_str(&self) -> Option<&str> {
        todo!()
    }

    pub fn as_f64(&self) -> Option<f64> {
        todo!()
    }

    pub fn as_bool(&self) -> Option<bool> {
        todo!()
    }

    /// Member lookup on objects (first match); `None` for non-objects.
    pub fn get(&self, key: &str) -> Option<&Value> {
        todo!()
    }

    /// Element lookup on arrays; `None` for non-arrays or out of range.
    pub fn at(&self, index: usize) -> Option<&Value> {
        todo!()
    }

    /// JSON-Pointer-like lookup: `""` is the root, `"/a/0/b"` walks members
    /// and indices. Paths not starting with `/` (except `""`) -> `None`.
    pub fn pointer(&self, path: &str) -> Option<&Value> {
        todo!()
    }

    /// Single-line output with no whitespace.
    pub fn compact(&self) -> String {
        todo!()
    }

    /// Multi-line output with 2-space indentation, no trailing newline.
    pub fn pretty(&self) -> String {
        todo!()
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: &str) -> Value {
        Value::String(x.to_string())
    }
    fn obj(members: Vec<(&str, Value)>) -> Value {
        Value::Object(members.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn sample() -> Value {
        obj(vec![
            ("name", s("ferris")),
            ("tags", Value::Array(vec![s("crab"), Value::Bool(true)])),
            ("meta", obj(vec![])),
        ])
    }

    #[test]
    fn type_names_and_accessors() {
        assert_eq!(Value::Null.type_name(), "null");
        assert_eq!(sample().type_name(), "object");
        assert_eq!(Value::Array(vec![]).type_name(), "array");
        assert_eq!(s("x").as_str(), Some("x"));
        assert_eq!(Value::Number(1.5).as_str(), None);
        assert_eq!(Value::Number(1.5).as_f64(), Some(1.5));
        assert_eq!(Value::Bool(true).as_bool(), Some(true));
        assert_eq!(Value::Null.as_bool(), None);
    }

    #[test]
    fn get_and_at() {
        let v = sample();
        assert_eq!(v.get("name").and_then(Value::as_str), Some("ferris"));
        assert_eq!(v.get("nope"), None);
        assert_eq!(s("str").get("name"), None);
        let tags = v.get("tags").unwrap();
        assert_eq!(tags.at(1), Some(&Value::Bool(true)));
        assert_eq!(tags.at(2), None);
        assert_eq!(v.at(0), None);
    }

    #[test]
    fn pointer_paths() {
        let v = sample();
        assert_eq!(v.pointer(""), Some(&v));
        assert_eq!(v.pointer("/name"), Some(&s("ferris")));
        assert_eq!(v.pointer("/tags/0"), Some(&s("crab")));
        assert_eq!(v.pointer("/meta"), Some(&obj(vec![])));
        assert_eq!(v.pointer("/tags/9"), None);
        assert_eq!(v.pointer("/tags/x"), None);
        assert_eq!(v.pointer("/name/0"), None);
        assert_eq!(v.pointer("name"), None);
    }

    #[test]
    fn numbers_format() {
        let n = |x: f64| Value::Number(x).compact();
        assert_eq!(n(3.0), "3");
        assert_eq!(n(-42.0), "-42");
        assert_eq!(n(-0.0), "0");
        assert_eq!(n(2.5), "2.5");
        assert_eq!(n(0.1), "0.1");
        assert_eq!(n(1e20), "100000000000000000000");
        assert_eq!(n(f64::NAN), "null");
        assert_eq!(n(f64::INFINITY), "null");
    }

    #[test]
    fn string_escaping() {
        assert_eq!(s("plain").compact(), r#""plain""#);
        assert_eq!(s("say \"hi\"").compact(), r#""say \"hi\"""#);
        assert_eq!(s("a\\b").compact(), r#""a\\b""#);
        assert_eq!(s("l1\nl2\tx\r").compact(), r#""l1\nl2\tx\r""#);
        assert_eq!(s("\u{1}\u{1f}").compact(), r#""\u0001\u001f""#);
        assert_eq!(s("héllo 🦀").compact(), "\"héllo 🦀\"");
    }

    #[test]
    fn compact_output() {
        assert_eq!(
            sample().compact(),
            r#"{"name":"ferris","tags":["crab",true],"meta":{}}"#
        );
        assert_eq!(Value::Array(vec![]).compact(), "[]");
        assert_eq!(Value::Null.compact(), "null");
        assert_eq!(obj(vec![("k\"", Value::Null)]).compact(), r#"{"k\"":null}"#);
    }

    #[test]
    fn pretty_output() {
        let expected = "{\n  \"name\": \"ferris\",\n  \"tags\": [\n    \"crab\",\n    true\n  ],\n  \"meta\": {}\n}";
        assert_eq!(sample().pretty(), expected);
        assert_eq!(Value::Bool(false).pretty(), "false");
        assert_eq!(Value::Array(vec![]).pretty(), "[]");
    }

    #[test]
    fn pretty_nested_arrays() {
        let v = Value::Array(vec![
            Value::Array(vec![Value::Number(1.0)]),
            Value::Array(vec![]),
            Value::Null,
        ]);
        assert_eq!(v.pretty(), "[\n  [\n    1\n  ],\n  [],\n  null\n]");
    }
}
