//! b06 fixed. `*rc` names a place inside an allocation that other `Rc`s may still share, so you
//! can't move out of it (E0507). Only `Box` supports moving out by deref, because a `Box` is
//! always the unique owner.
//!
//! `Rc::unwrap_or_clone` (stable since 1.76) moves the value out if this is the last strong
//! reference and clones it otherwise. It is the idiomatic one-liner for this.

use std::rc::Rc;

pub fn into_string(rc: Rc<String>) -> String {
    Rc::unwrap_or_clone(rc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works() {
        let a = Rc::new(String::from("x"));
        let b = Rc::clone(&a);
        assert_eq!(into_string(a), "x"); // shared: cloned
        assert_eq!(into_string(b), "x"); // unique: moved, no allocation
    }
}
