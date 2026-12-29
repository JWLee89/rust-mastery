//! b02 fixed. `Rc<T>` hands out only `&T`. If it gave `&mut T`, two owners could hold
//! `&mut` to the same `Vec` at once, which is exactly the aliasing that Rust forbids. `RefCell`
//! moves the "one writer XOR many readers" check to run time.
//!
//! Alternative: if only one owner ever writes, give that owner the value and lend `&` to the rest.
//! `Rc<RefCell<T>>` is a last resort, not a default (see the README section on its costs).

use std::cell::RefCell;
use std::rc::Rc;

pub fn shared_log() -> usize {
    let log = Rc::new(RefCell::new(Vec::new()));
    let other = Rc::clone(&log);
    log.borrow_mut().push("from log"); // guard is a temporary: released at the `;`
    other.borrow_mut().push("from other");
    log.borrow().len()
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::shared_log(), 2);
    }
}
