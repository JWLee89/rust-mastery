//! b12 fixed. Elision rules apply to `fn` signatures, not to closures. A closure's annotated
//! `|s: &str| -> &str` gets two independent inferred lifetimes, and the closure is not
//! higher-ranked over them, so "return the input" fails ("lifetime may not live long enough").

/// Fix 1: a nested `fn` item gets normal elision: `for<'a> fn(&'a str) -> &'a str`.
pub fn trim_all(lines: &[String]) -> Vec<&str> {
    fn trim(s: &str) -> &str {
        s.trim()
    }
    lines.iter().map(|l| trim(l)).collect()
}

/// Fix 2: give the closure an expected higher-ranked signature by passing it through a helper.
/// rustc uses the bound to infer the closure's signature as `for<'a> Fn(&'a str) -> &'a str`.
fn hr<F: for<'a> Fn(&'a str) -> &'a str>(f: F) -> F {
    f
}

pub fn trim_all_closure(lines: &[String]) -> Vec<&str> {
    let trim = hr(|s| s.trim());
    lines.iter().map(|l| trim(l)).collect()
}

// Fix 3 (simplest of all): `lines.iter().map(|l| l.trim()).collect()` — no named closure.

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let v = vec![" a ".to_string(), "b  ".to_string()];
        assert_eq!(super::trim_all(&v), ["a", "b"]);
        assert_eq!(super::trim_all_closure(&v), ["a", "b"]);
    }
}
