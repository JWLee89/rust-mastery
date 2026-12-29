//! # ex06 — `newtype!`: generating a whole API from one line
//!
//! **Difficulty:** ★★
//!
//! **Goal:** newtypes (`struct UserId(u64);`) are the cheapest type safety in Rust: zero runtime
//! cost, impossible to mix up a `UserId` with an `OrderId`. Their downside is boilerplate:
//! constructors, accessors, `From` both ways, `Display`... A macro removes it.
//!
//! The skeleton below already parses the input and declares every item. **Fill in every
//! `todo!()` inside the macro.** Two arms:
//!
//! ```text
//! newtype! {
//!     /// Doc comments and #[derive]s are forwarded to the struct.
//!     #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
//!     pub struct UserId(u64);
//! }
//! // generates: UserId::new(u64), .get() -> &u64, .into_inner() -> u64,
//! //            From<u64> for UserId, From<UserId> for u64, AsRef<u64>, Display (delegates to inner)
//!
//! newtype! {
//!     #[derive(Debug, Clone, PartialEq)]
//!     pub struct Email(String) validate |s: &String| s.contains('@');
//! }
//! // generates: Email::new(String) -> Result<Email, NewtypeError>, .get(), .into_inner(),
//! //            TryFrom<String> for Email (NOT From: construction can fail), AsRef, Display
//! ```
//!
//! **Concepts:** `$(#[$m:meta])*` to forward attributes (doc comments are `#[doc = "..."]`
//! attributes!), `vis` fragment, `ident`, `ty`, a closure passed as an `expr`, generating
//! multiple impls, `stringify!($name)`, why the validated variant must not implement `From`.
//!
//! **Hints (progressive):**
//! 1. Everything is already declared; you only write expressions like `Self(v)` and `self.0`.
//! 2. `Display`: `::core::fmt::Display::fmt(&self.0, f)` forwards formatting flags (width,
//!    precision) as well, unlike `write!(f, "{}", self.0)`.
//! 3. Validation: `let check = $check; if check(&v) { Ok(Self(v)) } else { Err(...) }`. Binding
//!    the closure first gives it a type before it is called.
//! 4. `NewtypeError { type_name: stringify!($name) }`.
//!
//! **Run:** `cargo test -p m12-exercises ex06`

use std::fmt;

/// Returned when a validated newtype rejects its input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewtypeError {
    /// Name of the newtype that rejected the value, e.g. `"Email"`.
    pub type_name: &'static str,
}

impl fmt::Display for NewtypeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid {}", self.type_name)
    }
}

impl std::error::Error for NewtypeError {}

macro_rules! newtype {
    // Arm 1: infallible newtype.
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident($inner:ty);
    ) => {
        $(#[$meta])*
        // `#[repr(transparent)]` guarantees the same layout and ABI as the inner type, so the
        // newtype is truly free, even across FFI.
        #[repr(transparent)]
        $vis struct $name($inner);

        impl $name {
            #[inline]
            pub fn new(value: $inner) -> Self {
                Self(value)
            }
            #[inline]
            pub fn get(&self) -> &$inner {
                &self.0
            }
            #[inline]
            pub fn into_inner(self) -> $inner {
                self.0
            }
        }

        impl ::core::convert::From<$inner> for $name {
            #[inline]
            fn from(value: $inner) -> Self {
                Self(value)
            }
        }

        // Implement `From<Newtype> for Inner`, never `Into` directly (clippy::from_over_into):
        // `From` gives you `Into` for free through the blanket impl.
        impl ::core::convert::From<$name> for $inner {
            #[inline]
            fn from(value: $name) -> Self {
                value.0
            }
        }

        newtype!(@common $name, $inner);
    };

    // Arm 2: validated newtype. The validator is any expression callable as `Fn(&Inner) -> bool`.
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident($inner:ty) validate $check:expr;
    ) => {
        $(#[$meta])*
        #[repr(transparent)]
        $vis struct $name($inner);

        impl $name {
            pub fn new(value: $inner) -> ::core::result::Result<Self, $crate::ex06_newtype_macro::NewtypeError> {
                // Bind the closure to give it a concrete type, then call it.
                let check = $check;
                if check(&value) {
                    Ok(Self(value))
                } else {
                    Err($crate::ex06_newtype_macro::NewtypeError { type_name: stringify!($name) })
                }
            }
            #[inline]
            pub fn get(&self) -> &$inner {
                &self.0
            }
            #[inline]
            pub fn into_inner(self) -> $inner {
                self.0
            }
        }

        // Fallible construction = `TryFrom`, never `From` (From must not fail or panic).
        impl ::core::convert::TryFrom<$inner> for $name {
            type Error = $crate::ex06_newtype_macro::NewtypeError;
            fn try_from(value: $inner) -> ::core::result::Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        newtype!(@common $name, $inner);
    };

    // Internal rule shared by both arms: avoids duplicating the impls.
    (@common $name:ident, $inner:ty) => {
        impl ::core::convert::AsRef<$inner> for $name {
            #[inline]
            fn as_ref(&self) -> &$inner {
                &self.0
            }
        }

        impl ::core::fmt::Display for $name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                // Delegating to the inner `Display::fmt` forwards width/precision/fill flags.
                ::core::fmt::Display::fmt(&self.0, f)
            }
        }
    };
}

newtype! {
    /// A user identifier. Cannot be confused with an `OrderId`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct UserId(u64);
}

newtype! {
    /// An order identifier.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct OrderId(u64);
}

newtype! {
    /// A display name (inner type is not `Copy`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Name(String);
}

newtype! {
    /// A (very loosely) validated e-mail address.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Email(String) validate |s: &String| s.contains('@') && !s.starts_with('@');
}

newtype! {
    /// A percentage in 0..=100.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Percent(u8) validate |p: &u8| *p <= 100;
}

/// Only accepts a `UserId`: passing an `OrderId` or a raw `u64` is a compile error.
pub fn lookup(id: UserId) -> String {
    format!("user #{id}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn construct_and_access() {
        let id = UserId::new(42);
        assert_eq!(*id.get(), 42);
        assert_eq!(id.into_inner(), 42);
        assert_eq!(lookup(id), "user #42");
    }

    #[test]
    fn from_both_ways() {
        let id: UserId = 7.into();
        let raw: u64 = id.into();
        assert_eq!(raw, 7);
        assert_eq!(UserId::from(9), UserId::new(9));
    }

    #[test]
    fn derives_are_forwarded() {
        let mut set = HashSet::new();
        set.insert(UserId::new(1));
        set.insert(UserId::new(1));
        set.insert(UserId::new(2));
        assert_eq!(set.len(), 2);
        assert!(UserId::new(1) < UserId::new(2));
        assert_eq!(format!("{:?}", OrderId::new(3)), "OrderId(3)");
    }

    #[test]
    fn display_forwards_format_flags() {
        assert_eq!(format!("{}", UserId::new(5)), "5");
        assert_eq!(format!("[{:>4}]", UserId::new(5)), "[   5]");
        assert_eq!(format!("[{:<6}]", Name::new("ann".into())), "[ann   ]");
    }

    #[test]
    fn non_copy_inner() {
        let n = Name::new(String::from("ferris"));
        assert_eq!(n.as_ref().len(), 6);
        let s: String = n.clone().into();
        assert_eq!(s, "ferris");
        assert_eq!(n.into_inner(), "ferris");
    }

    #[test]
    fn zero_cost() {
        assert_eq!(std::mem::size_of::<UserId>(), std::mem::size_of::<u64>());
        assert_eq!(std::mem::size_of::<Name>(), std::mem::size_of::<String>());
        assert_eq!(std::mem::align_of::<Percent>(), 1);
    }

    #[test]
    fn validated_ok() {
        let e = Email::new("a@b.c".to_string()).unwrap();
        assert_eq!(e.get(), "a@b.c");
        assert_eq!(e.to_string(), "a@b.c");
        assert_eq!(Percent::new(100).map(|p| p.into_inner()), Ok(100));
    }

    #[test]
    fn validated_err_names_the_type() {
        let err = Email::new("nope".to_string()).unwrap_err();
        assert_eq!(err, NewtypeError { type_name: "Email" });
        assert_eq!(err.to_string(), "invalid Email");
        assert_eq!(Percent::new(101).unwrap_err().type_name, "Percent");
        assert!(Email::new("@x".to_string()).is_err());
    }

    #[test]
    fn validated_try_from() {
        let p: Result<Percent, _> = 50u8.try_into();
        assert_eq!(p.map(|p| *p.as_ref()), Ok(50));
        assert!(Percent::try_from(255).is_err());
    }
}
