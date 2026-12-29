//! b10 fixed. A type with `Drop` can't be destructured (E0509): its destructor expects all
//! fields to still be there. Suppress the destructor with `ManuallyDrop`, then move the
//! fields out with `ptr::read`.

use std::mem::ManuallyDrop;
use std::ptr;

pub struct Tracked {
    buf: Vec<u8>,
    len: usize,
}

impl Drop for Tracked {
    fn drop(&mut self) {
        println!("dropping Tracked with {} bytes", self.len);
    }
}

impl Tracked {
    pub fn into_parts(self) -> (Vec<u8>, usize) {
        let this = ManuallyDrop::new(self); // Tracked::drop will never run
        // SAFETY: `this.buf` is initialized, and since `this` is never dropped, the Vec we
        // read out ends up with exactly one owner (the caller).
        let buf = unsafe { ptr::read(&this.buf) };
        (buf, this.len)
    }
    // Safe alternative: `let buf = std::mem::take(&mut self.buf);` (needs `mut self`): it
    // leaves an empty Vec behind, and Drop still runs (and prints) afterwards.
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let t = super::Tracked {
            buf: vec![1, 2],
            len: 2,
        };
        assert_eq!(t.into_parts(), (vec![1, 2], 2));
    }
}
