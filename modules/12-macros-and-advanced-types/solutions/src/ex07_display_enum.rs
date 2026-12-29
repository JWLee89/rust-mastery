//! # ex07 — `display_enum!`: a C-like enum with `Display`, `FromStr` and `ALL`
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** every codebase has enums like `Color`, `Method`, `LogLevel` that must round-trip
//! through strings. Writing `Display` + `FromStr` + an `ALL` list by hand means keeping four lists
//! in sync. A macro keeps **one** list.
//!
//! ```text
//! display_enum! {
//!     #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
//!     pub enum Method {
//!         Get => "GET",
//!         Post => "POST",
//!         Delete,            // no text: defaults to the variant name, "Delete"
//!     }
//! }
//! ```
//!
//! Generated API (the skeleton declares it; you fill the bodies, using repetitions):
//! * `Method::ALL: &'static [Method]` in declaration order, `Method::COUNT: usize`.
//! * `fn as_str(&self) -> &'static str` returning the text.
//! * `Display` (must honor width/alignment: `format!("{:>6}", m)`), via `f.pad`.
//! * `FromStr` (exact, case-sensitive match on the text) with `Err = ParseEnumError`.
//! * `fn next(self) -> Self`: the following variant in declaration order, wrapping around.
//!
//! **Concepts:** optional fragments `$(=> $text:literal)?`, an internal rule (`@text`) to choose
//! between an explicit literal and `stringify!($variant)`, repetitions inside `match` arms,
//! associated consts built from repetitions, rvalue static promotion (`&[A, B]` as `&'static`).
//!
//! **Hints (progressive):**
//! 1. Write the internal rule first: `(@text $v:ident) => { stringify!($v) }` and
//!    `(@text $v:ident $t:literal) => { $t }`. Call it as `display_enum!(@text $variant $($text)?)`.
//!    The internal arms must come *before* the main arm.
//! 2. `ALL`: `&[$(Self::$variant),*]`. `COUNT`: `Self::ALL.len()` (`<[T]>::len` is a `const fn`).
//! 3. `from_str`: a `match s { $( x if x == display_enum!(@text ...) => Ok(Self::$variant), )* _ => Err(..) }`
//!    works; so does a loop over `Self::ALL` comparing `as_str()`.
//! 4. `next`: find the index of `self` in `ALL` (`position`), then `ALL[(i + 1) % COUNT]`.
//!    That needs `PartialEq`; or cast: unit-only enums support `self as usize` (discriminants are
//!    0, 1, 2... in declaration order when none are given explicitly).
//!
//! **Run:** `cargo test -p m12-exercises ex07`

use std::fmt;

/// Error returned by the generated `FromStr` impls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseEnumError {
    pub type_name: &'static str,
    pub input: String,
}

impl fmt::Display for ParseEnumError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown {}: {:?}", self.type_name, self.input)
    }
}

impl std::error::Error for ParseEnumError {}

macro_rules! display_enum {
    // Internal rules first, so user input can never reach the main arm with an `@` token.
    (@text $v:ident) => { stringify!($v) };
    (@text $v:ident $t:literal) => { $t };

    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($variant:ident $(=> $text:literal)?),* $(,)?
        }
    ) => {
        $(#[$meta])*
        $vis enum $name {
            $($variant),*
        }

        impl $name {
            /// Every variant, in declaration order.
            // Rvalue static promotion: a constant array of unit variants is promoted to a
            // `'static` allocation, so `&[...]` here has type `&'static [Self]`.
            pub const ALL: &'static [Self] = &[$(Self::$variant),*];
            pub const COUNT: usize = Self::ALL.len();

            pub fn as_str(&self) -> &'static str {
                match self {
                    $(Self::$variant => display_enum!(@text $variant $($text)?),)*
                }
            }

            // For a one-variant enum COUNT is 1 and clippy (modulo_one) flags `% 1` inside the
            // expansion. The code is still correct (always index 0), so allow it locally.
            #[allow(clippy::modulo_one)]
            pub fn next(self) -> Self {
                // Unit-only enum without explicit discriminants: `as usize` is the declaration
                // index. Cheaper than searching ALL, and needs no PartialEq.
                Self::ALL[(self as usize + 1) % Self::COUNT]
            }
        }

        impl ::core::fmt::Display for $name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                // `pad` (not `write_str`) so `{:>8}` and friends work.
                f.pad(self.as_str())
            }
        }

        impl ::core::str::FromStr for $name {
            type Err = $crate::ex07_display_enum::ParseEnumError;
            fn from_str(s: &str) -> ::core::result::Result<Self, Self::Err> {
                // A linear scan is the right call for a handful of variants: no allocation, no
                // hashing, branch-predictable. For hundreds of variants, generate a `match` on
                // string literals instead (the compiler can turn that into a decision tree).
                Self::ALL
                    .iter()
                    .copied()
                    .find(|v| v.as_str() == s)
                    .ok_or_else(|| $crate::ex07_display_enum::ParseEnumError {
                        type_name: stringify!($name),
                        input: s.to_owned(),
                    })
            }
        }
    };
}

display_enum! {
    /// HTTP methods (subset).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum Method {
        Get => "GET",
        Post => "POST",
        Put => "PUT",
        Delete,
    }
}

display_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Color { Red => "red", Green => "green", Blue => "blue", }
}

display_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Single { Only }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_and_count() {
        assert_eq!(
            Method::ALL,
            &[Method::Get, Method::Post, Method::Put, Method::Delete]
        );
        assert_eq!(Method::COUNT, 4);
        assert_eq!(Color::COUNT, 3);
        assert_eq!(Single::ALL, &[Single::Only]);
    }

    #[test]
    fn as_str_with_and_without_explicit_text() {
        assert_eq!(Method::Get.as_str(), "GET");
        assert_eq!(Method::Delete.as_str(), "Delete");
        assert_eq!(Single::Only.as_str(), "Only");
        assert_eq!(Color::Green.as_str(), "green");
    }

    #[test]
    fn display_honors_padding() {
        assert_eq!(Method::Post.to_string(), "POST");
        assert_eq!(format!("[{:>6}]", Method::Get), "[   GET]");
        assert_eq!(format!("[{:-<5}]", Color::Red), "[red--]");
    }

    #[test]
    fn from_str_round_trip() {
        assert_eq!(Method::ALL.len(), 4, "ALL must list every variant");
        for &m in Method::ALL {
            assert_eq!(m.to_string().parse::<Method>(), Ok(m));
        }
        for &c in Color::ALL {
            assert_eq!(c.as_str().parse::<Color>(), Ok(c));
        }
    }

    #[test]
    fn from_str_is_exact() {
        let err = "get".parse::<Method>().unwrap_err();
        assert_eq!(
            err,
            ParseEnumError {
                type_name: "Method",
                input: "get".into()
            }
        );
        assert_eq!(err.to_string(), "unknown Method: \"get\"");
        assert!("Red".parse::<Color>().is_err());
        assert!("".parse::<Color>().is_err());
    }

    #[test]
    fn next_wraps_around() {
        assert_eq!(Method::Get.next(), Method::Post);
        assert_eq!(Method::Delete.next(), Method::Get);
        assert_eq!(Single::Only.next(), Single::Only);
        let mut c = Color::Red;
        for _ in 0..Color::COUNT {
            c = c.next();
        }
        assert_eq!(c, Color::Red);
    }

    #[test]
    fn enum_is_one_byte() {
        assert_eq!(std::mem::size_of::<Method>(), 1);
    }
}
