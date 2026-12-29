//! b07 fixed. `self.items.borrow()` creates a `Ref` guard *inside* the function. A plain `&String`
//! can't outlive it (E0515), and that's good: once the guard is dropped, the `RefCell` would allow
//! a `borrow_mut()` that clears the vector while you still hold the `&String`.
//!
//! Fix: return the guard, projected onto the element with `Ref::map`. The caller holds the
//! borrow for as long as they hold the `Ref`.

use std::cell::{Ref, RefCell};

pub struct Inbox {
    items: RefCell<Vec<String>>,
}

impl Inbox {
    pub fn new(items: Vec<String>) -> Self {
        Inbox { items: RefCell::new(items) }
    }

    /// `None` instead of a panic for an empty inbox. `Ref::filter_map` projects to an Option-ish result.
    pub fn first(&self) -> Option<Ref<'_, String>> {
        Ref::filter_map(self.items.borrow(), |v| v.first()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works() {
        let inbox = Inbox::new(vec!["a".into(), "b".into()]);
        assert_eq!(&*inbox.first().unwrap(), "a");
        assert!(Inbox::new(vec![]).first().is_none());
    }
}
