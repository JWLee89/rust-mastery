// FIXED. The orphan rule (coherence) forbids `impl ForeignTrait for ForeignType`: if two crates
// both did it, the compiler couldn't choose. Wrap the foreign type in a local newtype; the newtype
// is zero-cost (same layout as the Vec) and becomes a natural home for domain methods.
//
// About `Deref<Target = Vec<String>>`: tempting (all Vec methods "for free"), but it's the
// Deref-polymorphism anti-pattern. It leaks the representation, lets callers bypass invariants
// (`tags.push("")` would work through DerefMut), and makes method resolution surprising. Expose
// exactly what you mean instead: `iter`, `len`, `as_slice`, `From`, `IntoIterator`.

use std::fmt;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags(Vec<String>);

impl Tags {
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> std::slice::Iter<'_, String> {
        self.0.iter()
    }
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }
}

impl From<Vec<String>> for Tags {
    fn from(v: Vec<String>) -> Self {
        Tags(v)
    }
}

impl<'a> IntoIterator for &'a Tags {
    type Item = &'a String;
    type IntoIter = std::slice::Iter<'a, String>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl fmt::Display for Tags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}]", self.0.join(", "))
    }
}

pub fn show(tags: Vec<String>) -> String {
    Tags::from(tags).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_and_is_zero_cost() {
        assert_eq!(show(vec!["a".into(), "b".into()]), "[a, b]");
        assert_eq!(
            std::mem::size_of::<Tags>(),
            std::mem::size_of::<Vec<String>>()
        );
        let t = Tags::from(vec!["x".to_string()]);
        assert_eq!((t.len(), t.is_empty(), t.as_slice().len()), (1, false, 1));
        assert_eq!(t.iter().count(), (&t).into_iter().count());
    }
}
