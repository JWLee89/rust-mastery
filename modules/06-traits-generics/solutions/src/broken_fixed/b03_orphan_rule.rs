//! b03 — E0117: the orphan rule.
//!
//! **Why it fails:** `Display` (trait) and `Vec<String>` (type) are both defined outside this
//! crate. If any crate could implement any foreign trait for any foreign type, two crates could
//! both write `impl Display for Vec<String>`, and a program depending on both would have two
//! conflicting impls (coherence would break). So an impl needs at least one *local* type or trait.
//!
//! **Fix:** the newtype pattern. `Tags` is local, so `impl Display for Tags` is fine. It costs
//! nothing at runtime: `size_of::<Tags>() == size_of::<Vec<String>>()`. We also write directly
//! to the formatter instead of `join`, which would allocate a temporary `String`.

use std::fmt;

pub struct Tags(pub Vec<String>);

impl fmt::Display for Tags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, t) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            f.write_str(t)?;
        }
        Ok(())
    }
}

pub fn render(tags: Vec<String>) -> String {
    Tags(tags).to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn renders_comma_separated() {
        assert_eq!(super::render(vec!["a".into(), "b".into(), "c".into()]), "a, b, c");
        assert_eq!(super::render(vec![]), "");
        assert_eq!(size_of::<super::Tags>(), size_of::<Vec<String>>());
    }
}
