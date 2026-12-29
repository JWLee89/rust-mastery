//! b02 — E0425: macro hygiene.
//!
//! **Why it fails:** `macro_rules!` is *hygienic for local variables*: every identifier carries the
//! "syntax context" of where it was written. The `count` inside the macro body was written in the
//! macro definition, so it refers to a `count` visible *at the definition site*, and there is none.
//! The caller's `let mut count` has a different syntax context, so the two never unify.
//! (Items such as functions, types and statics are *not* hygienic in `macro_rules!`; only locals
//! and labels are.)
//!
//! **Fix:** let the caller hand the identifier in. An `$name:ident` token keeps the caller's
//! syntax context, so it resolves to the caller's variable.

macro_rules! bump {
    ($counter:ident) => {
        $counter += 1;
    };
}

pub fn three() -> u32 {
    let mut count = 0;
    bump!(count);
    bump!(count);
    bump!(count);
    count
}

#[cfg(test)]
mod tests {
    #[test]
    fn bumps_callers_variable() {
        assert_eq!(super::three(), 3);
    }
}
