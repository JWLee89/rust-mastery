//! b10 fixed. A `Weak<T>` doesn't keep `T` alive, so the value may already be gone. That's why
//! `Weak` doesn't implement `Deref`, and `n.parent.name` is "no field `name` on `Weak<Node>`"
//! (E0609). `upgrade()` checks the strong count and, if it's > 0, gives you a temporary `Rc`
//! that keeps the parent alive while you use it.

use std::rc::{Rc, Weak};

pub struct Node {
    pub name: String,
    pub parent: Weak<Node>,
}

pub fn parent_name(n: &Rc<Node>) -> Option<String> {
    n.parent.upgrade().map(|p| p.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works() {
        let root = Rc::new(Node { name: "root".into(), parent: Weak::new() });
        let child = Rc::new(Node { name: "c".into(), parent: Rc::downgrade(&root) });
        assert_eq!(parent_name(&child).as_deref(), Some("root"));
        drop(root);
        assert_eq!(parent_name(&child), None);
    }
}
