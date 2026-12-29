//! b08 fixed. When `self` goes out of scope, `Drop::drop(&mut self)` runs and expects every field
//! to be intact. Moving `name` out would leave a hole for `drop` to read (E0509). Instead, swap a
//! cheap placeholder in with `mem::take` (an empty `String` doesn't allocate). The destructor
//! still runs, and it sees the empty name.
//!
//! Alternative: store `Option<String>` and `take()` it, so `drop` can tell "already handed out".

use std::mem;

pub struct Connection {
    name: String,
}

impl Drop for Connection {
    fn drop(&mut self) {
        if !self.name.is_empty() {
            // real code would close a socket here
        }
    }
}

impl Connection {
    pub fn new(name: &str) -> Self {
        Connection { name: name.to_string() }
    }

    pub fn into_name(mut self) -> String {
        mem::take(&mut self.name)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::Connection::new("db").into_name(), "db");
    }
}
