//! b11 fixed. `Drop::drop` takes `&mut self`, so after calling it `g` would still exist, and the
//! compiler would run the destructor again at scope end (a double free, for types that own memory).
//! Hence E0040. `std::mem::drop` (in the prelude as `drop`) is literally
//! `pub fn drop<T>(_x: T) {}`: it *moves* the value in, and the move ends `g`'s life.

pub struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {}
}

pub fn work() -> bool {
    let g = Guard;
    drop(g); // moved: destructor runs at the end of `mem::drop`, exactly once
    // ... slow work without the guard ...
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert!(super::work());
    }
}
