//! # ex05 — Stop the clone spam
//!
//! **Difficulty:** ★★ (refactor-to-idiomatic)
//!
//! **Goal:** the original code "fixed" every borrow-checker complaint with `.clone()`:
//!
//! ```text
//! fn longest_word(text: String) -> String { ... words.clone() ... w.to_string() ... }
//! fn normalize_whitespace(s: &str) -> String { /* always allocates */ }
//! fn all_tags(posts: &Vec<Post>) -> Vec<String> { posts.clone().iter()... t.clone() ... }
//! fn names(users: Vec<User>) -> Vec<String> { users.iter().map(|u| u.name.clone()).collect() }
//! fn rename(user: &mut User, new: &str) -> String { let old = user.name.clone(); ... }
//! ```
//!
//! Rewrite each one so it borrows when it can, moves when it owns, and allocates only when it
//! must. Every function below has zero unnecessary heap allocations in the solution.
//!
//! **Concepts:** returning borrows tied to an input (`&str` from `&str`), `Cow<'_, str>` for
//! "maybe modified", `into_iter()` to move out of an owned `Vec`, `std::mem::replace` / `take`
//! to move out from behind `&mut`, clippy `redundant_clone`, `unnecessary_to_owned`.
//!
//! **Hints (progressive):**
//! 1. `longest_word`: `split_whitespace()` yields `&str` slices *of the input*. Use
//!    `max_by_key`? Careful, it returns the **last** maximum on ties; we want the first. A `fold`
//!    or `reduce` with `>` handles that.
//! 2. `normalize_whitespace`: first decide whether anything needs changing (any char that is
//!    whitespace but not `' '`, any double space, leading/trailing space). If not, `Cow::Borrowed`.
//!    Otherwise `split_whitespace().collect::<Vec<_>>().join(" ")` (or a manual loop).
//! 3. `all_tags`: collect `&str`s into a `BTreeSet<&str>` for sorted + deduped, then into a Vec.
//! 4. `rename`: `std::mem::replace(&mut user.name, new.into())` returns the old value.
//!
//! **Run:** `cargo test -p m14-exercises ex05`

use std::borrow::Cow;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    pub title: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub name: String,
    pub email: String,
}

/// The first longest whitespace-separated word, borrowed from `text`.
pub fn longest_word(text: &str) -> Option<&str> {
    // `reduce` keeps the accumulator unless a strictly longer word appears -> first wins on ties.
    // (`max_by_key(|w| w.len())` would return the *last* of equal maxima.)
    text.split_whitespace()
        .reduce(|best, w| if w.len() > best.len() { w } else { best })
}

/// Collapse every run of whitespace to one `' '` and trim both ends.
/// Returns `Cow::Borrowed` (no allocation) when the input is already normalized.
pub fn normalize_whitespace(s: &str) -> Cow<'_, str> {
    if is_normalized(s) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    for (i, word) in s.split_whitespace().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(word);
    }
    Cow::Owned(out)
}

fn is_normalized(s: &str) -> bool {
    let mut prev_space = true; // treat start as "after a space" -> catches a leading space
    for c in s.chars() {
        if c.is_whitespace() {
            if c != ' ' || prev_space {
                return false;
            }
            prev_space = true;
        } else {
            prev_space = false;
        }
    }
    // A trailing space leaves prev_space == true; an empty string is normalized.
    !prev_space || s.is_empty()
}

/// Every distinct tag across all posts, sorted, borrowed from the posts.
pub fn all_tags(posts: &[Post]) -> Vec<&str> {
    // BTreeSet both sorts and dedups; `String::as_str` borrows instead of cloning.
    posts
        .iter()
        .flat_map(|p| p.tags.iter().map(String::as_str))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Consume the users and keep only their names. We own the Vec, so move the Strings out.
pub fn names(users: Vec<User>) -> Vec<String> {
    // `into_iter()` yields owned `User`s; `u.name` moves the String (no clone, no alloc for the
    // strings; the result Vec is one allocation sized exactly via `size_hint`).
    users.into_iter().map(|u| u.name).collect()
}

/// Replace the user's name, returning the old one without cloning it.
pub fn rename(user: &mut User, new_name: impl Into<String>) -> String {
    // You cannot move out of `&mut` (that would leave a hole). `mem::replace` swaps a new value in
    // and hands the old one back: the canonical "move out from behind a reference" tool.
    std::mem::replace(&mut user.name, new_name.into())
}

/// Take the email out, leaving an empty String behind (`String::new()` does not allocate).
pub fn take_email(user: &mut User) -> String {
    std::mem::take(&mut user.email)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(name: &str, email: &str) -> User {
        User {
            name: name.into(),
            email: email.into(),
        }
    }

    #[test]
    fn longest_word_borrows_from_input_and_first_wins_ties() {
        let text = String::from("the quick brown fox jumps");
        let w = longest_word(&text).unwrap();
        assert_eq!(w, "quick");
        // The result points into `text`'s buffer: no allocation happened.
        let range = text.as_ptr() as usize..text.as_ptr() as usize + text.len();
        assert!(range.contains(&(w.as_ptr() as usize)));
        assert_eq!(longest_word("   "), None);
        assert_eq!(longest_word("a bb cc d"), Some("bb"));
    }

    #[test]
    fn normalize_borrows_when_clean() {
        for clean in ["", "a", "hello world", "a b c"] {
            assert!(
                matches!(normalize_whitespace(clean), Cow::Borrowed(_)),
                "{clean:?} should borrow"
            );
        }
    }

    #[test]
    fn normalize_allocates_when_dirty() {
        let cases = [
            ("  hello", "hello"),
            ("hello  ", "hello"),
            ("a  b", "a b"),
            ("a\tb", "a b"),
            ("a\n\n b ", "a b"),
            ("   ", ""),
            (" ", ""),
        ];
        for (input, want) in cases {
            let got = normalize_whitespace(input);
            assert!(matches!(got, Cow::Owned(_)), "{input:?} should allocate");
            assert_eq!(got, want, "input {input:?}");
        }
    }

    #[test]
    fn all_tags_sorted_dedup_borrowed() {
        let posts = vec![
            Post {
                title: "a".into(),
                tags: vec!["rust".into(), "api".into()],
            },
            Post {
                title: "b".into(),
                tags: vec!["rust".into(), "perf".into()],
            },
            Post {
                title: "c".into(),
                tags: vec![],
            },
        ];
        assert_eq!(all_tags(&posts), ["api", "perf", "rust"]);
        assert!(all_tags(&[]).is_empty());
    }

    #[test]
    fn names_moves_strings() {
        let users = vec![user("ann", "a@x"), user("bob", "b@x")];
        let ptr = users[0].name.as_ptr();
        let ns = names(users);
        assert_eq!(ns, ["ann", "bob"]);
        assert_eq!(
            ns[0].as_ptr(),
            ptr,
            "the String buffer should be moved, not copied"
        );
    }

    #[test]
    fn rename_returns_old_without_clone() {
        let mut u = user("old", "e@x");
        let ptr = u.name.as_ptr();
        let old = rename(&mut u, "new");
        assert_eq!(old, "old");
        assert_eq!(old.as_ptr(), ptr);
        assert_eq!(u.name, "new");
        let _ = rename(&mut u, String::from("newer"));
        assert_eq!(u.name, "newer");
    }

    #[test]
    fn take_email_leaves_empty() {
        let mut u = user("n", "me@example.com");
        assert_eq!(take_email(&mut u), "me@example.com");
        assert_eq!(u.email, "");
        assert_eq!(u.email.capacity(), 0);
    }
}
