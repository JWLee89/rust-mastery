//! b05 — E0119: a blanket impl already covers `i32`.
//!
//! **Why it fails:** `impl<T: Debug> Describe for T` covers every `Debug` type, and `i32: Debug`,
//! so `impl Describe for i32` is a second impl for the same type. Coherence requires at most one
//! impl per (trait, type). Overlapping impls with "the more specific one wins" is called
//! *specialization*; it is unstable (and has soundness issues), so stable Rust rejects overlap.
//! Note that the error appears even though rustc could "pick one": coherence is global, and the
//! compiler also reasons about impls that *could* be added upstream later.
//!
//! **Fix (newtype):** keep the blanket impl, and give integers a wrapper with its own `Display`.
//! `Pretty(5)` is not `Debug`, so the blanket impl doesn't cover it. Alternatives: drop the blanket
//! impl and implement per type (perhaps via a macro, module 12), or split into two traits
//! (`Describe` with a default method + opt-in `impl Describe for MyType {}`).

use std::fmt::Debug;

pub trait Describe {
    fn describe(&self) -> String;
}

impl<T: Debug> Describe for T {
    fn describe(&self) -> String {
        format!("<{self:?}>")
    }
}

/// Deliberately *not* `Debug`, so it is outside the blanket impl.
pub struct Pretty(pub i32);

pub trait PrettyDescribe {
    fn describe_pretty(&self) -> String;
}

impl PrettyDescribe for Pretty {
    fn describe_pretty(&self) -> String {
        format!("the integer {}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blanket_and_custom() {
        assert_eq!(5.describe(), "<5>");
        assert_eq!(Pretty(5).describe_pretty(), "the integer 5");
    }
}
