//! b04 fixed. `Cell::get` is only defined for `T: Copy`: it copies the value out, so no reference
//! into the cell ever exists. `String` isn't `Copy`. Two options:
//!
//! 1. Keep `Cell` and *move* the value out and back with `take` (needs `T: Default`), as below.
//! 2. Switch to `RefCell<String>` and return `self.text.borrow().clone()`. That is clearer if
//!    you read often. Option 1 shows that `Cell` works for any `T` if you only ever move values.

use std::cell::Cell;

pub struct Status {
    text: Cell<String>,
}

impl Status {
    pub fn new(s: &str) -> Self {
        Status { text: Cell::new(s.to_string()) }
    }

    pub fn current(&self) -> String {
        let s = self.text.take(); // leaves String::new() behind (no allocation)
        let copy = s.clone();
        self.text.set(s); // put the original back
        copy
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let s = super::Status::new("ok");
        assert_eq!(s.current(), "ok");
        assert_eq!(s.current(), "ok");
    }
}
