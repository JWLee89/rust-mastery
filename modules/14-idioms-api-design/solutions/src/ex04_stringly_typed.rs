//! # ex04 — From stringly-typed to strongly-typed
//!
//! **Difficulty:** ★★ (refactor-to-idiomatic)
//!
//! **Goal:** the original code passed account status around as `&str` and compared strings
//! everywhere:
//!
//! ```text
//! fn can_login(status: &str) -> bool { status == "active" }      // "Active"? "actve"?
//! fn suspend(status: &str) -> Result<String, String> { ... }
//! ```
//!
//! Parse the string **once at the boundary** into an enum, then let the compiler check every use.
//! Implement `FromStr` (lenient: trims, case-insensitive) and `Display` (canonical lowercase),
//! and a state machine `transition` that rejects illegal moves with a typed error.
//!
//! **Concepts:** `FromStr`/`Display` round-trip, error types that keep the bad input,
//! exhaustive `match` (adding a variant breaks every match = the compiler finds all call sites),
//! `Copy` enums passed by value.
//!
//! **Hints (progressive):**
//! 1. `s.trim().to_ascii_lowercase()` then `match` on `.as_str()`.
//! 2. `ParseStatusError` should store the original (untrimmed) input for the message.
//! 3. Transitions: Active -Suspend-> Suspended -Reactivate-> Active; Active|Suspended -Delete->
//!    Deleted; everything else is `InvalidTransition { from, event }`. Match on the tuple
//!    `(self, event)`.
//!
//! **Run:** `cargo test -p m14-exercises ex04`

use std::error::Error;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    Active,
    Suspended,
    Deleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Suspend,
    Reactivate,
    Delete,
}

/// Error for unrecognised status strings. Keeps the input so the message is actionable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseStatusError {
    input: String,
}

impl ParseStatusError {
    pub fn input(&self) -> &str {
        &self.input
    }
}

impl fmt::Display for ParseStatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Error messages: lowercase, no trailing punctuation (C-GOOD-ERR).
        write!(
            f,
            "unknown status {:?} (expected active, suspended or deleted)",
            self.input
        )
    }
}

impl Error for ParseStatusError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTransition {
    pub from: Status,
    pub event: Event,
}

impl fmt::Display for InvalidTransition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "cannot apply {:?} to a {} account",
            self.event, self.from
        )
    }
}

impl Error for InvalidTransition {}

impl FromStr for Status {
    type Err = ParseStatusError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // One small allocation at the boundary is fine; everything downstream is a 1-byte enum.
        match s.trim().to_ascii_lowercase().as_str() {
            "active" => Ok(Status::Active),
            "suspended" => Ok(Status::Suspended),
            "deleted" => Ok(Status::Deleted),
            _ => Err(ParseStatusError {
                input: s.to_owned(),
            }),
        }
    }
}

impl Status {
    /// Canonical spelling, `&'static str` so `Display` and logging need no allocation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Status::Active => "active",
            Status::Suspended => "suspended",
            Status::Deleted => "deleted",
        }
    }

    pub const fn can_login(self) -> bool {
        // `matches!` is the idiom for "is it one of these variants".
        matches!(self, Status::Active)
    }

    pub fn transition(self, event: Event) -> Result<Status, InvalidTransition> {
        use Event::*;
        use Status::*;
        match (self, event) {
            (Active, Suspend) => Ok(Suspended),
            (Suspended, Reactivate) => Ok(Active),
            (Active | Suspended, Delete) => Ok(Deleted),
            (from, event) => Err(InvalidTransition { from, event }),
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // `f.pad` (not `write_str`) honours width/alignment flags like `{:>10}`.
        f.pad(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_is_lenient() {
        assert_eq!("active".parse(), Ok(Status::Active));
        assert_eq!("  SUSPENDED\n".parse(), Ok(Status::Suspended));
        assert_eq!("Deleted".parse::<Status>(), Ok(Status::Deleted));
    }

    #[test]
    fn parse_error_keeps_input() {
        let err = " actve ".parse::<Status>().unwrap_err();
        assert_eq!(err.input(), " actve ");
        assert_eq!(
            err.to_string(),
            "unknown status \" actve \" (expected active, suspended or deleted)"
        );
        assert!("".parse::<Status>().is_err());
    }

    #[test]
    fn display_roundtrips() {
        for s in [Status::Active, Status::Suspended, Status::Deleted] {
            assert_eq!(s.to_string().parse::<Status>(), Ok(s));
        }
        assert_eq!(format!("[{:>8}]", Status::Active), "[  active]");
    }

    #[test]
    fn only_active_can_login() {
        assert!(Status::Active.can_login());
        assert!(!Status::Suspended.can_login());
        assert!(!Status::Deleted.can_login());
    }

    #[test]
    fn legal_transitions() {
        assert_eq!(
            Status::Active.transition(Event::Suspend),
            Ok(Status::Suspended)
        );
        assert_eq!(
            Status::Suspended.transition(Event::Reactivate),
            Ok(Status::Active)
        );
        assert_eq!(
            Status::Active.transition(Event::Delete),
            Ok(Status::Deleted)
        );
        assert_eq!(
            Status::Suspended.transition(Event::Delete),
            Ok(Status::Deleted)
        );
    }

    #[test]
    fn illegal_transitions() {
        let cases = [
            (Status::Active, Event::Reactivate),
            (Status::Suspended, Event::Suspend),
            (Status::Deleted, Event::Reactivate),
            (Status::Deleted, Event::Delete),
            (Status::Deleted, Event::Suspend),
        ];
        for (from, event) in cases {
            assert_eq!(
                from.transition(event),
                Err(InvalidTransition { from, event })
            );
        }
        let msg = Status::Deleted
            .transition(Event::Suspend)
            .unwrap_err()
            .to_string();
        assert_eq!(msg, "cannot apply Suspend to a deleted account");
    }

    #[test]
    fn status_is_one_byte() {
        assert_eq!(std::mem::size_of::<Status>(), 1);
    }
}
