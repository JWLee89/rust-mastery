//! b13 fixed. A struct cannot hold a safe reference into its own field: moving the struct (which
//! every return does) would, in general, invalidate the reference, and the type system has no
//! lifetime that means "as long as my sibling field". (`String`'s heap buffer happens not to move,
//! but the compiler cannot know that, and for inline data such as `[u8; 64]` it WOULD move.)
//!
//! Fix: store indices (a `Range<usize>`) and slice on demand. 16 bytes, no lifetimes, freely
//! movable. Slicing re-checks bounds and char boundaries (a few instructions).
//! Other options: compute on demand; split into owner + view types (`Document` owns, a separate
//! `DocumentView<'a>` borrows); `Pin` + unsafe (module 10/11); crates like `self_cell`/`ouroboros`.

use std::ops::Range;

pub struct Document {
    text: String,
    first_line: Range<usize>,
}

impl Document {
    pub fn first_line(&self) -> &str {
        &self.text[self.first_line.clone()]
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

pub fn load(raw: &str) -> Document {
    let text = raw.to_owned();
    let len = text.lines().next().map_or(0, str::len);
    Document {
        text,
        first_line: 0..len,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let d = super::load("title\nbody");
        let moved = d; // moving is fine: no internal pointers
        assert_eq!(moved.first_line(), "title");
        assert_eq!(super::load("").first_line(), "");
    }
}
