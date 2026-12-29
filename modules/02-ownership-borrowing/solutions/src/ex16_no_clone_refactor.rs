//! # ex16 — Refactor away "clone to appease the borrow checker" ★★★
//!
//! **Goal:** each function below has a *clone-happy* reference version shown in the doc
//! comment. It compiles, but it either allocates needlessly or (worse) is subtly wrong.
//! Implement the same behavior **without `.clone()` / `.to_string()` / `.to_owned()`**
//! on the data. The tests check heap pointers, so hidden clones are detected.
//!
//! Techniques: restructure into phases (compute first, mutate after), use indices
//! instead of references, `split_at_mut` / `get_disjoint_mut`, scoping, return borrows
//! instead of owned copies, mutate in place.
//!
//! **Hints:**
//! 1. `top_scorer`: return `Option<&str>` borrowing from the slice.
//! 2. `promote_best`: find the *index* of the max first (shared borrow ends), then
//!    mutate `players[idx]`.
//! 3. `normalize_names`: `make_ascii_lowercase` + `truncate` modify in place; no new Strings.
//! 4. `append_suffix_from`: `get_two_mut` from ex11, or split, or read the length into a
//!    local `usize` first if that's all you need.
//!
//! Run: `cargo test -p m02-exercises ex16`

#[derive(Debug, PartialEq)]
pub struct Player {
    pub name: String,
    pub score: u32,
    pub rank: u32,
}

/// Name of the player with the highest score (first on ties).
///
/// Clone-happy version:
/// ```ignore
/// pub fn top_scorer(players: &[Player]) -> Option<String> {
///     let mut best: Option<Player> = None;          // forces cloning each candidate
///     for p in players {
///         if best.as_ref().is_none_or(|b| p.score > b.score) {
///             best = Some(Player { name: p.name.clone(), ..*p });
///         }
///     }
///     best.map(|b| b.name)
/// }
/// ```
pub fn top_scorer(players: &[Player]) -> Option<&str> {
    // Track a *reference* to the best player; no copies at all.
    let mut best: Option<&Player> = None;
    for p in players {
        if best.is_none_or(|b| p.score > b.score) {
            best = Some(p);
        }
    }
    best.map(|p| p.name.as_str())
}

/// Increment `rank` of the player with the highest score (first on ties).
///
/// Clone-happy version (and WRONG — it mutates a copy):
/// ```ignore
/// pub fn promote_best(players: &mut [Player]) {
///     let snapshot: Vec<Player> = players.iter().map(|p| Player { name: p.name.clone(), ..*p }).collect();
///     let best = snapshot.iter().max_by_key(|p| p.score);
///     if let Some(b) = best { /* ...now how do we find it in `players`? by name?! */ }
/// }
/// ```
pub fn promote_best(players: &mut [Player]) {
    // Phase 1 (shared borrow): find an index. Phase 2 (mutable borrow): mutate.
    // NLL ends the shared borrow after phase 1, so the phases don't conflict.
    let mut best_idx = None;
    for (i, p) in players.iter().enumerate() {
        if best_idx.is_none_or(|b: usize| p.score > players[b].score) {
            best_idx = Some(i);
        }
    }
    if let Some(i) = best_idx {
        players[i].rank += 1;
    }
}

/// Trim to at most `max_len` bytes (ASCII names) and lowercase, in place.
///
/// Clone-happy version:
/// ```ignore
/// pub fn normalize_names(names: &mut Vec<String>, max_len: usize) {
///     let copy = names.clone();
///     names.clear();
///     for n in copy { names.push(n[..n.len().min(max_len)].to_lowercase()); }
/// }
/// ```
pub fn normalize_names(names: &mut [String], max_len: usize) {
    // `&mut [String]` is enough: we never change the number of elements, so asking
    // for `&mut Vec<String>` would over-constrain callers (arrays, sub-slices).
    for n in names.iter_mut() {
        n.truncate(max_len); // panics on non-char-boundary; ASCII names only, per spec
        n.make_ascii_lowercase();
    }
}

/// Append a copy of `names[src]`'s text to `names[dst]` (`src != dst`, both in bounds).
/// Returns false (and does nothing) on invalid indices.
///
/// Clone-happy version:
/// ```ignore
/// let suffix = names[src].clone();      // allocates a whole String just to read it
/// names[dst].push_str(&suffix);
/// ```
pub fn append_suffix_from(names: &mut [String], src: usize, dst: usize) -> bool {
    if src == dst || src >= names.len() || dst >= names.len() {
        return false;
    }
    // Two disjoint borrows: shared for `src`, mutable for `dst`.
    let (src_s, dst_s): (&String, &mut String) = if src < dst {
        let (l, r) = names.split_at_mut(dst);
        (&l[src], &mut r[0])
    } else {
        let (l, r) = names.split_at_mut(src);
        (&r[0], &mut l[dst])
    };
    dst_s.push_str(src_s);
    true
}

/// Total length (bytes) of all names, then push a summary line `"total=N"`.
///
/// Clone-happy version:
/// ```ignore
/// let snapshot = log.clone();                      // "because log is borrowed"
/// let total: usize = snapshot.iter().map(|s| s.len()).sum();
/// log.push(format!("total={total}"));
/// ```
pub fn push_total(log: &mut Vec<String>) {
    // The iterator's shared borrow ends when `sum` returns, so `push` is fine.
    // A plain `usize` escapes the borrow — no snapshot needed.
    let total: usize = log.iter().map(String::len).sum();
    log.push(format!("total={total}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roster() -> Vec<Player> {
        vec![
            Player { name: "Ann".into(), score: 30, rank: 1 },
            Player { name: "Bob".into(), score: 50, rank: 1 },
            Player { name: "Cid".into(), score: 50, rank: 1 },
        ]
    }

    #[test]
    fn top_scorer_borrows() {
        let r = roster();
        let name = top_scorer(&r).unwrap();
        assert_eq!(name, "Bob");
        assert_eq!(name.as_ptr(), r[1].name.as_ptr(), "must borrow, not clone");
        assert_eq!(top_scorer(&[]), None);
    }

    #[test]
    fn promote_mutates_the_real_player() {
        let mut r = roster();
        promote_best(&mut r);
        assert_eq!(r.iter().map(|p| p.rank).collect::<Vec<_>>(), [1, 2, 1]);
        let mut empty: Vec<Player> = vec![];
        promote_best(&mut empty);
    }

    #[test]
    fn normalize_in_place() {
        let mut v: Vec<String> = vec!["ALICE".into(), "Bo".into(), "".into()];
        let ptr0 = v[0].as_ptr();
        normalize_names(&mut v, 3);
        assert_eq!(v, ["ali", "bo", ""]);
        assert_eq!(v[0].as_ptr(), ptr0, "same buffer, mutated in place");
    }

    #[test]
    fn append_suffix_both_directions() {
        let mut v: Vec<String> = vec!["a".into(), "b".into(), "c".into()];
        assert!(append_suffix_from(&mut v, 0, 2));
        assert_eq!(v, ["a", "b", "ca"]);
        assert!(append_suffix_from(&mut v, 2, 1));
        assert_eq!(v, ["a", "bca", "ca"]);
        assert!(!append_suffix_from(&mut v, 1, 1));
        assert!(!append_suffix_from(&mut v, 0, 3));
        assert_eq!(v, ["a", "bca", "ca"]);
    }

    #[test]
    fn total_then_push() {
        let mut log = vec!["ab".to_string(), "cde".to_string()];
        push_total(&mut log);
        assert_eq!(log, ["ab", "cde", "total=5"]);
        let mut empty = vec![];
        push_total(&mut empty);
        assert_eq!(empty, ["total=0"]);
    }
}
