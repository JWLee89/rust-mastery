//! # Exercise 07 — Slice patterns (★★)
//!
//! **Goal:** let the *shape* of a slice drive control flow: `[]`, `[x]`,
//! `[first, .., last]`, `[head, tail @ ..]`, byte-signature matching and URL
//! routing.
//!
//! **Concepts:** slice patterns, `..` rest patterns, `name @ ..` sub-slice
//! bindings, literal bytes in patterns (`b'P'`), or-patterns inside slices
//! (`b'7' | b'9'`), recursion on sub-slices, default binding modes on `&[T]`.
//!
//! **Hints (progressive):**
//! 1. Matching `xs: &[i32]` with `[a, b]` binds `a: &i32` and `b: &i32`.
//! 2. `[first, .., last]` needs at least 2 elements; `[x]` must come first or
//!    be handled separately to cover length 1.
//! 3. `is_palindrome`: `[] | [_] => true`, `[a, mid @ .., b] => a == b && is_palindrome(mid)`.
//! 4. Magic numbers: PNG `89 50 4E 47`, GIF `"GIF87a"`/`"GIF89a"`, PDF `"%PDF"`,
//!    ZIP `"PK" 03 04`, ELF `7F "ELF"`.
//! 5. `route`: split the path on `/`, drop empty segments, collect to
//!    `Vec<&str>`, then `match segments.as_slice() { ... }`.
//!
//! **Run:** `cargo test -p m03-exercises ex07`

/// `[]` -> "empty"; `[x]` -> "one: x"; `[a, b]` -> "two: a and b";
/// longer -> "many: first=F, last=L (n=N)".
pub fn describe(xs: &[i32]) -> String {
    match xs {
        [] => "empty".to_string(),
        [x] => format!("one: {x}"),
        [a, b] => format!("two: {a} and {b}"),
        // `..` matches any number (including zero) of middle elements, but
        // the arms above already took lengths 0..=2, so here n >= 3.
        [first, .., last] => format!("many: first={first}, last={last} (n={})", xs.len()),
    }
}

/// First and last element; for a single element both are that element.
pub fn first_last<T>(xs: &[T]) -> Option<(&T, &T)> {
    match xs {
        [] => None,
        [only] => Some((only, only)),
        [first, .., last] => Some((first, last)),
    }
    // Alternative: Some((xs.first()?, xs.last()?)) — shorter, equally fast.
}

pub fn is_palindrome<T: PartialEq>(xs: &[T]) -> bool {
    match xs {
        [] | [_] => true,
        // `mid @ ..` binds the middle sub-slice (a `&[T]`, no copying).
        [a, mid @ .., b] => a == b && is_palindrome(mid),
    }
    // This recursion is a tail call in spirit but Rust does NOT guarantee
    // tail-call elimination. For huge inputs prefer a loop with two indices.
}

/// Sum adjacent pairs: [1,2,3,4,5] -> [3,7,5].
pub fn sum_pairs(xs: &[i32]) -> Vec<i32> {
    let mut out = Vec::with_capacity(xs.len().div_ceil(2));
    let mut rest = xs;
    // while-let + slice pattern = "peel elements off the front".
    while let [a, b, tail @ ..] = rest {
        out.push(a + b);
        rest = tail;
    }
    // At most one element can be left over.
    if let [last] = rest {
        out.push(*last);
    }
    out
    // Alternative (Module 05): xs.chunks(2).map(|c| c.iter().sum()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Png,
    Gif,
    Pdf,
    Zip,
    Elf,
    Unknown,
}

pub fn sniff(bytes: &[u8]) -> FileKind {
    // Patterns can contain byte literals and nested or-patterns. The compiler
    // turns this into a decision tree over bytes[0], bytes[1], ... with a
    // length check first, so it's as fast as hand-written comparisons.
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => FileKind::Png,
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => FileKind::Gif,
        [b'%', b'P', b'D', b'F', ..] => FileKind::Pdf,
        [b'P', b'K', 3, 4, ..] => FileKind::Zip,
        [0x7F, b'E', b'L', b'F', ..] => FileKind::Elf,
        _ => FileKind::Unknown,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Home,
    ListUsers,
    GetUser(u32),
    UserPosts(u32),
    GetPost { user: u32, post: u32 },
    /// Everything under /static, re-joined with '/'.
    Static(String),
    NotFound,
}

/// Route a URL path like "/users/42/posts". Empty segments ("//", trailing
/// '/') are ignored. Ids must parse as u32, otherwise `NotFound`.
pub fn route(path: &str) -> Route {
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    // `let ... else` would also work for each id; here a guard-free match with
    // a small helper keeps every arm on one line.
    let id = |s: &str| s.parse::<u32>().ok();
    match segs.as_slice() {
        [] => Route::Home,
        ["users"] => Route::ListUsers,
        ["users", uid] => id(uid).map_or(Route::NotFound, Route::GetUser),
        ["users", uid, "posts"] => id(uid).map_or(Route::NotFound, Route::UserPosts),
        ["users", uid, "posts", pid] => match (id(uid), id(pid)) {
            (Some(user), Some(post)) => Route::GetPost { user, post },
            _ => Route::NotFound,
        },
        ["static", rest @ ..] if !rest.is_empty() => Route::Static(rest.join("/")),
        _ => Route::NotFound,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describe_all_lengths() {
        assert_eq!(describe(&[]), "empty");
        assert_eq!(describe(&[5]), "one: 5");
        assert_eq!(describe(&[1, 2]), "two: 1 and 2");
        assert_eq!(describe(&[1, 2, 3]), "many: first=1, last=3 (n=3)");
        assert_eq!(describe(&[9, 0, 0, 0, -1]), "many: first=9, last=-1 (n=5)");
    }

    #[test]
    fn first_last_cases() {
        assert_eq!(first_last::<i32>(&[]), None);
        assert_eq!(first_last(&[7]), Some((&7, &7)));
        assert_eq!(first_last(&["a", "b", "c"]), Some((&"a", &"c")));
    }

    #[test]
    fn palindromes() {
        assert!(is_palindrome::<u8>(&[]));
        assert!(is_palindrome(&[1]));
        assert!(is_palindrome(&[1, 1]));
        assert!(is_palindrome(&[1, 2, 1]));
        assert!(is_palindrome("racecar".as_bytes()));
        assert!(!is_palindrome(&[1, 2]));
        assert!(!is_palindrome(&[1, 2, 3, 2, 2]));
    }

    #[test]
    fn sum_pairs_even_odd_empty() {
        assert_eq!(sum_pairs(&[1, 2, 3, 4]), vec![3, 7]);
        assert_eq!(sum_pairs(&[1, 2, 3, 4, 5]), vec![3, 7, 5]);
        assert_eq!(sum_pairs(&[42]), vec![42]);
        assert_eq!(sum_pairs(&[]), Vec::<i32>::new());
    }

    #[test]
    fn sniff_known_formats() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n...."), FileKind::Png);
        assert_eq!(sniff(b"GIF87a...."), FileKind::Gif);
        assert_eq!(sniff(b"GIF89a"), FileKind::Gif);
        assert_eq!(sniff(b"%PDF-1.7"), FileKind::Pdf);
        assert_eq!(sniff(b"PK\x03\x04rest"), FileKind::Zip);
        assert_eq!(sniff(b"\x7fELF\x02\x01"), FileKind::Elf);
    }

    #[test]
    fn sniff_rejects_near_misses_and_short_input() {
        assert_eq!(sniff(b"GIF88a"), FileKind::Unknown);
        assert_eq!(sniff(b"GIF89"), FileKind::Unknown, "too short");
        assert_eq!(sniff(b"PK\x05\x06"), FileKind::Unknown);
        assert_eq!(sniff(b"%PD"), FileKind::Unknown);
        assert_eq!(sniff(b""), FileKind::Unknown);
        assert_eq!(sniff(b"\x89PNx"), FileKind::Unknown);
    }

    #[test]
    fn routes_basic() {
        assert_eq!(route("/"), Route::Home);
        assert_eq!(route(""), Route::Home);
        assert_eq!(route("/users"), Route::ListUsers);
        assert_eq!(route("/users/"), Route::ListUsers);
        assert_eq!(route("/users/42"), Route::GetUser(42));
        assert_eq!(route("users//42/"), Route::GetUser(42));
        assert_eq!(route("/users/42/posts"), Route::UserPosts(42));
        assert_eq!(route("/users/1/posts/2"), Route::GetPost { user: 1, post: 2 });
    }

    #[test]
    fn routes_static() {
        assert_eq!(route("/static/css/site.css"), Route::Static("css/site.css".into()));
        assert_eq!(route("/static/a"), Route::Static("a".into()));
        assert_eq!(route("/static"), Route::NotFound);
        assert_eq!(route("/static/"), Route::NotFound);
    }

    #[test]
    fn routes_not_found() {
        assert_eq!(route("/users/abc"), Route::NotFound);
        assert_eq!(route("/users/-1"), Route::NotFound);
        assert_eq!(route("/users/1/posts/x"), Route::NotFound);
        assert_eq!(route("/users/1/comments"), Route::NotFound);
        assert_eq!(route("/admin"), Route::NotFound);
        assert_eq!(route("/USERS"), Route::NotFound, "case-sensitive");
    }
}
