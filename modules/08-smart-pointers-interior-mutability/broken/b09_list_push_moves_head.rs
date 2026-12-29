//! b09 — the classic first linked-list error (E0507)
//!
//! Task: make `push` compile without cloning and without `unsafe`.
//! Run:  rustc --edition 2024 --crate-type lib broken/b09_list_push_moves_head.rs
//!
//! Hint 1: Through `&mut self` you may change `self.head`, but you can't leave it empty, not even briefly.
//! Hint 2: `Option::take` (or `std::mem::replace`) swaps in `None` and gives you the old value.

pub struct Stack {
    head: Option<Box<Node>>,
}

struct Node {
    elem: i32,
    next: Option<Box<Node>>,
}

impl Stack {
    pub fn push(&mut self, elem: i32) {
        let node = Box::new(Node { elem, next: self.head });
        self.head = Some(node);
    }
}
