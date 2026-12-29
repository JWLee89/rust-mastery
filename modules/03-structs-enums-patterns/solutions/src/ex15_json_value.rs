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
        match self {
            Value::Null => "null",
            Value::Bool(_) => "bool",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s), // &String -> &str by deref coercion
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match *self {
            Value::Number(n) => Some(n), // `match *self` is fine: f64 is Copy
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        if let Value::Bool(b) = *self { Some(b) } else { None }
    }

    /// Member lookup on objects (first match); `None` for non-objects.
    pub fn get(&self, key: &str) -> Option<&Value> {
        let Value::Object(members) = self else {
            return None;
        };
        members.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Element lookup on arrays; `None` for non-arrays or out of range.
    pub fn at(&self, index: usize) -> Option<&Value> {
        match self {
            Value::Array(items) => items.get(index), // `get`, never `[i]`: no panics
            _ => None,
        }
    }

    /// JSON-Pointer-like lookup: `""` is the root, `"/a/0/b"` walks members
    /// and indices. Paths not starting with `/` (except `""`) -> `None`.
    pub fn pointer(&self, path: &str) -> Option<&Value> {
        if path.is_empty() {
            return Some(self);
        }
        let rest = path.strip_prefix('/')?;
        let mut cur = self;
        for seg in rest.split('/') {
            cur = match cur {
                Value::Object(_) => cur.get(seg)?,
                Value::Array(_) => cur.at(seg.parse().ok()?)?,
                _ => return None,
            };
        }
        Some(cur)
    }

    /// Single-line output with no whitespace.
    pub fn compact(&self) -> String {
        let mut out = String::new();
        self.write_compact(&mut out);
        out
    }

    /// Multi-line output with 2-space indentation, no trailing newline.
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        self.write_pretty(&mut out, 0);
        out
    }

    // One `&mut String` threaded through the recursion: each nested call
    // appends instead of allocating and concatenating its own String.
    fn write_compact(&self, out: &mut String) {
        match self {
            Value::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write_compact(out);
                }
                out.push(']');
            }
            Value::Object(members) => {
                out.push('{');
                for (i, (k, v)) in members.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_escaped(out, k);
                    out.push(':');
                    v.write_compact(out);
                }
                out.push('}');
            }
            scalar => write_scalar(out, scalar),
        }
    }

    fn write_pretty(&self, out: &mut String, depth: usize) {
        match self {
            // Guards: empty containers are a special case in the format, so
            // give them their own arms *before* the general ones.
            Value::Array(items) if items.is_empty() => out.push_str("[]"),
            Value::Object(members) if members.is_empty() => out.push_str("{}"),
            Value::Array(items) => {
                out.push_str("[\n");
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(",\n");
                    }
                    indent(out, depth + 1);
                    item.write_pretty(out, depth + 1);
                }
                out.push('\n');
                indent(out, depth);
                out.push(']');
            }
            Value::Object(members) => {
                out.push_str("{\n");
                for (i, (k, v)) in members.iter().enumerate() {
                    if i > 0 {
                        out.push_str(",\n");
                    }
                    indent(out, depth + 1);
                    write_escaped(out, k);
                    out.push_str(": ");
                    v.write_pretty(out, depth + 1);
                }
                out.push('\n');
                indent(out, depth);
                out.push('}');
            }
            scalar => write_scalar(out, scalar),
        }
    }
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn write_scalar(out: &mut String, v: &Value) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => write_number(out, *n),
        Value::String(s) => write_escaped(out, s),
        Value::Array(_) | Value::Object(_) => unreachable!("containers handled by caller"),
    }
}

fn write_number(out: &mut String, n: f64) {
    if !n.is_finite() {
        out.push_str("null");
    } else if n.fract() == 0.0 && n.abs() < 1e15 {
        // Exact: every integer below 2^53 is representable, and 1e15 < 2^53.
        // `as i64` also turns -0.0 into 0.
        let _ = write!(out, "{}", n as i64);
    } else {
        let _ = write!(out, "{n}");
    }
}

fn write_escaped(out: &mut String, s: &str) {
    out.reserve(s.len() + 2); // common case: nothing to escape
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            // Range pattern on char: all remaining control characters.
            '\u{0}'..='\u{1f}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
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
