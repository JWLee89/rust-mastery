//! # Exercise 09 — Binding modes: predict the types, then use them (★★)
//!
//! **Goal:** build an exact mental model of *default binding modes* ("match
//! ergonomics"): when you match a reference with a non-reference pattern, the
//! compiler auto-dereferences and switches bindings to `ref` / `ref mut`.
//!
//! **Part A — predict.** Each `qN` function must return the type of a binding
//! in a snippet, written exactly as `std::any::type_name` prints it for
//! primitives, e.g. `"u8"`, `"&u8"`, `"&mut i32"`, `"&&u8"`, `"&[u8]"`.
//! Predict on paper *first*, then fill in and run the tests.
//!
//! **Part B — use.** Implement the functions below without writing `ref`,
//! `ref mut`, `&` or `*` inside patterns: let default binding modes do the work.
//! (In edition 2024 writing `ref`/`mut`/`&` inside an *implicitly borrowing*
//! pattern is a hard error anyway; see `broken/b05_explicit_ref_2024.rs`.)
//!
//! **Hints (progressive):**
//! 1. Rule: matching `&T` against a non-`&` pattern derefs and sets the mode to
//!    `ref`; matching `&mut T` sets `ref mut` (unless already `ref`).
//! 2. Multiple layers of `&` collapse: matching `&&(u8,)` with `(x,)` gives `x: &u8`.
//! 3. The mode only changes when the pattern "goes through" a reference. A
//!    reference *stored inside* the value is bound as-is: `Some(x)` against
//!    `&Option<&u8>` gives `x: &&u8`.
//! 4. Part B: `for slot in slots { if let Some(x) = slot { *x += 1 } }`.
//!
//! **Run:** `cargo test -p m03-exercises ex09`

// ---------------- Part A: predict ----------------

/// ```ignore
/// let pair = &(1u8, 2u16);
/// let (a, b) = pair;          // type of b?
/// ```
pub fn q1() -> &'static str {
    "&u16"
}

/// ```ignore
/// let mut opt = Some(5i32);
/// if let Some(x) = &mut opt { /* type of x? */ }
/// ```
pub fn q2() -> &'static str {
    "&mut i32"
}

/// ```ignore
/// let r: &Option<u8> = &Some(3);
/// if let &Some(x) = r { /* type of x? (explicit & pattern: mode stays move) */ }
/// ```
pub fn q3() -> &'static str {
    "u8"
}

/// ```ignore
/// let t = &&(1u8,);
/// let (x,) = t;               // type of x?
/// ```
pub fn q4() -> &'static str {
    "&u8"
}

/// ```ignore
/// let Some(x) = &Some(&5u8) else { return };   // type of x?
/// ```
pub fn q5() -> &'static str {
    "&&u8"
}

/// ```ignore
/// let s: &[u8] = &[1, 2, 3];
/// if let [_, rest @ ..] = s { /* type of rest? */ }
/// ```
pub fn q6() -> &'static str {
    "&[u8]"
}

/// ```ignore
/// let tup = (1u8, &2u16);
/// let (p, q) = tup;           // type of p? (no reference was matched through)
/// ```
pub fn q7() -> &'static str {
    "u8"
}

/// ```ignore
/// let v = &mut (1u8, 2u8);
/// let (a, _) = v;             // type of a?
/// ```
pub fn q8() -> &'static str {
    "&mut u8"
}

// ---------------- Part B: use ----------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub nickname: Option<String>,
}

impl Person {
    pub fn new(name: &str, nickname: Option<&str>) -> Self {
        Self {
            name: name.to_string(),
            nickname: nickname.map(str::to_string),
        }
    }
}

/// Add 1 to every `Some` in place; leave `None`s alone.
// clippy::manual_flatten would suggest `for x in slots.iter_mut().flatten()`
// (iterator adapters are Module 05); here the point is the binding mode.
#[allow(clippy::manual_flatten)]
pub fn bump_all(slots: &mut [Option<u32>]) {
    for slot in slots {
        // slot: &mut Option<u32>; `Some(x)` derefs it and binds x: &mut u32.
        if let Some(x) = slot {
            *x += 1;
        }
    }
}

/// Total length (bytes) of every person's display name: the nickname if
/// present, otherwise the name.
pub fn display_len(people: &[Person]) -> usize {
    let mut total = 0;
    for p in people {
        // Matching &Option<String>: n is &String. No clone, no move.
        total += match &p.nickname {
            Some(n) => n.len(),
            None => p.name.len(),
        };
    }
    total
    // Alternative: p.nickname.as_ref().map_or(p.name.len(), String::len)
}

/// Consume the people, returning owned display names (no clones!).
pub fn into_display_names(people: Vec<Person>) -> Vec<String> {
    let mut out = Vec::with_capacity(people.len());
    // Destructuring by value in a `for` pattern moves the Strings out.
    for Person { name, nickname } in people {
        out.push(nickname.unwrap_or(name));
    }
    out
}

/// Rename the first person; return false if the slice is empty.
pub fn rename_first(people: &mut [Person], new_name: &str) -> bool {
    // Slice pattern through &mut [Person]: first is &mut Person.
    if let [first, ..] = people {
        first.name = new_name.to_string();
        true
    } else {
        false
    }
}

/// Clear the nickname of everyone called `name`; return how many were cleared
/// (people who had no nickname don't count).
pub fn clear_nicknames_of(people: &mut [Person], name: &str) -> usize {
    let mut cleared = 0;
    for p in people {
        // `nick @ Some(_)` under the `ref mut` default mode binds
        // nick: &mut Option<String> (the whole field), after checking it's Some.
        if let Person {
            name: n,
            nickname: nick @ Some(_),
        } = p
            && n == name
        {
            *nick = None;
            cleared += 1;
        }
    }
    cleared
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::any::type_name_of_val as type_of;

    // Each test runs the snippet and compares the *real* type with your answer.
    // Note: we pass `&binding` so type_name_of_val reports the binding's type.

    #[test]
    fn predict_q1() {
        let pair = &(1u8, 2u16);
        let (_a, b) = pair;
        assert_eq!(q1(), type_of(&b));
    }

    #[test]
    fn predict_q2() {
        let mut opt = Some(5i32);
        if let Some(x) = &mut opt {
            assert_eq!(q2(), type_of(&x));
        }
    }

    #[test]
    fn predict_q3() {
        let r: &Option<u8> = &Some(3);
        if let &Some(x) = r {
            assert_eq!(q3(), type_of(&x));
        }
    }

    #[test]
    fn predict_q4() {
        let t = &&(1u8,);
        let (x,) = t;
        assert_eq!(q4(), type_of(&x));
    }

    #[test]
    fn predict_q5() {
        let Some(x) = &Some(&5u8) else { return };
        assert_eq!(q5(), type_of(&x));
    }

    #[test]
    fn predict_q6() {
        let s: &[u8] = &[1, 2, 3];
        if let [_, rest @ ..] = s {
            assert_eq!(q6(), type_of(&rest));
        }
    }

    #[test]
    fn predict_q7() {
        let tup = (1u8, &2u16);
        let (p, _q) = tup;
        assert_eq!(q7(), type_of(&p));
    }

    #[test]
    fn predict_q8() {
        let v = &mut (1u8, 2u8);
        let (a, _) = v;
        assert_eq!(q8(), type_of(&a));
    }

    #[test]
    fn bump_all_in_place() {
        let mut v = [Some(1), None, Some(41)];
        bump_all(&mut v);
        assert_eq!(v, [Some(2), None, Some(42)]);
        bump_all(&mut []);
    }

    fn people() -> Vec<Person> {
        vec![
            Person::new("Alexander", Some("Alex")),
            Person::new("Bo", None),
            Person::new("Alexander", None),
        ]
    }

    #[test]
    fn display_len_prefers_nickname() {
        assert_eq!(display_len(&people()), 4 + 2 + 9);
        assert_eq!(display_len(&[]), 0);
    }

    #[test]
    fn into_display_names_moves() {
        assert_eq!(into_display_names(people()), vec!["Alex", "Bo", "Alexander"]);
        assert!(into_display_names(vec![]).is_empty());
    }

    #[test]
    fn rename_first_cases() {
        let mut ps = people();
        assert!(rename_first(&mut ps, "Zed"));
        assert_eq!(ps[0].name, "Zed");
        assert_eq!(ps[0].nickname.as_deref(), Some("Alex"));
        assert!(!rename_first(&mut [], "Nobody"));
    }

    #[test]
    fn clear_nicknames_counts_only_cleared() {
        let mut ps = people();
        ps.push(Person::new("Alexander", Some("Xander")));
        assert_eq!(clear_nicknames_of(&mut ps, "Alexander"), 2);
        assert!(ps.iter().all(|p| p.nickname.is_none()));
        assert_eq!(clear_nicknames_of(&mut ps, "Alexander"), 0);
        assert_eq!(clear_nicknames_of(&mut ps, "Nobody"), 0);
    }
}
