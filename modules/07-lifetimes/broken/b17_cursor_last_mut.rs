//! b17 — walking a linked list with a `&mut` cursor (E0499, another Polonius-only case)
//!
//! Task: return a mutable reference to the LAST node. Make it compile on stable, no `unsafe`.
//! Run:  rustc --edition 2024 --crate-type lib broken/b17_cursor_last_mut.rs
//!
//! Hint 1: `while let Some(next) = &mut cur.next` borrows `cur.next` for the whole loop's result
//!         region, because on SOME path that borrow flows into the return value.
//! Hint 2: Test with a short-lived borrow (`cur.next.is_some()`), then take the long borrow
//!         only on the path where you definitely move the cursor.

pub struct Node {
    pub val: i32,
    pub next: Option<Box<Node>>,
}

pub fn last_mut(head: &mut Node) -> &mut Node {
    let mut cur = head;
    while let Some(next) = &mut cur.next {
        cur = next;
    }
    cur
}
