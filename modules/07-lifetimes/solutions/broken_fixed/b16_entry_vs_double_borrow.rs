//! b16 fixed. `first: &u32` points INTO the map's table. Inserting may grow the table and move
//! every value, so the shared borrow must end before any mutation (E0502 prevents a dangling
//! pointer). Don't hold references into a collection across mutations of it: copy the value out,
//! or look it up again at the end.

use std::collections::HashMap;

pub fn count(words: &[&str], focus: &str) -> u32 {
    let mut counts: HashMap<&str, u32> = HashMap::new();
    for &w in words {
        *counts.entry(w).or_insert(0) += 1;
    }
    // Look up at the end (short borrow), copying the u32 out.
    counts.get(focus).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::count(&["a", "b", "a"], "a"), 2);
        assert_eq!(super::count(&["a"], "z"), 0);
    }
}
