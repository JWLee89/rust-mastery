//! # ex14 — Designing ownership-transfer APIs ★★
//!
//! **Goal:** choose `self`, `&self`, `&mut self`, `T`, `&T` deliberately so the API
//! *documents* who owns what — and so callers never need to clone.
//!
//! * `Message::new(to, body)` takes owned `String`s (it stores them).
//! * `with_header(self, ..) -> Self` — a consuming builder: chainable, no clones.
//! * `into_parts(self)` — give the fields back to the caller (the `into_*` convention).
//! * `Outbox::send(&mut self, Message)` — the outbox takes ownership of the message.
//! * `Outbox::peek(&self) -> Option<&Message>` — look without taking.
//! * `Outbox::drain_to(&mut self, ..)` — move every message to a recipient-filtered Vec.
//! * `Outbox::retract(&mut self, id) -> Option<Message>` — remove one and hand it back.
//!
//! **Concepts:** `self` vs `&self` vs `&mut self` receivers; the API-guidelines naming
//! convention (`as_` borrowed→borrowed cheap, `to_` expensive, `into_` consuming);
//! accepting `impl Into<String>` to let callers pass `&str` *or* `String`
//! (previewed here; traits are module 06).
//!
//! **Hints:**
//! 1. `with_header`: `mut self`, push, return `self`.
//! 2. `drain_to`: iterate with `Vec::extract_if` or do it by hand:
//!    `let all = mem::take(&mut self.queue);` then partition by value.
//! 3. `retract`: `position` then `Vec::remove` (keeps order).
//!
//! Run: `cargo test -p m02-exercises ex14`

use std::mem;

#[derive(Debug, PartialEq)]
pub struct Message {
    id: u64,
    to: String,
    body: String,
    headers: Vec<(String, String)>,
}

impl Message {
    /// `impl Into<String>`: callers can pass `"literal"` (allocates once here) or an
    /// owned `String` (moved in, zero copies). Monomorphized; no runtime cost.
    pub fn new(id: u64, to: impl Into<String>, body: impl Into<String>) -> Self {
        Message {
            id,
            to: to.into(),
            body: body.into(),
            headers: Vec::new(),
        }
    }

    /// Consuming builder step. Moving a `Message` is a 24*3 + 8 byte memcpy at most,
    /// and usually optimized away entirely.
    #[must_use]
    pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((key.into(), value.into()));
        self
    }

    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn to(&self) -> &str {
        &self.to
    }
    pub fn body(&self) -> &str {
        &self.body
    }
    pub fn header(&self, key: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Give the owned fields back (no clones). `self` is consumed.
    pub fn into_parts(self) -> (String, String) {
        (self.to, self.body)
    }
}

#[derive(Debug, Default)]
pub struct Outbox {
    queue: Vec<Message>,
}

impl Outbox {
    pub fn new() -> Self {
        Self::default()
    }

    /// Take ownership of `msg`. After this call, the caller can't use it (moved).
    pub fn send(&mut self, msg: Message) {
        self.queue.push(msg);
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// The oldest message, borrowed.
    pub fn peek(&self) -> Option<&Message> {
        self.queue.first()
    }

    /// Mutable access to a queued message by id (e.g., to fix a typo before sending).
    pub fn find_mut(&mut self, id: u64) -> Option<&mut Message> {
        self.queue.iter_mut().find(|m| m.id == id)
    }

    /// Remove the message with `id` and return it to the caller, preserving order.
    pub fn retract(&mut self, id: u64) -> Option<Message> {
        let idx = self.queue.iter().position(|m| m.id == id)?;
        Some(self.queue.remove(idx))
    }

    /// Move every message addressed to `to` out of the outbox (in order) and return them.
    /// Other messages stay, in order.
    pub fn drain_to(&mut self, to: &str) -> Vec<Message> {
        // Take the whole Vec (O(1)), then move each Message to one side or the other.
        // Every Message is moved exactly once; none is cloned.
        let (matching, rest): (Vec<Message>, Vec<Message>) =
            mem::take(&mut self.queue).into_iter().partition(|m| m.to == to);
        self.queue = rest;
        matching
        // Alternative (Rust 1.87+): `self.queue.extract_if(.., |m| m.to == to).collect()`
        // which avoids allocating a second Vec for `rest`.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_chains_without_clone() {
        let body = String::from("hi there");
        let ptr = body.as_ptr();
        let m = Message::new(1, "ann", body)
            .with_header("prio", "high")
            .with_header("lang", String::from("en"));
        assert_eq!(m.header("prio"), Some("high"));
        assert_eq!(m.header("lang"), Some("en"));
        assert_eq!(m.header("nope"), None);
        assert_eq!(m.body().as_ptr(), ptr, "body String moved in, not copied");
    }

    #[test]
    fn into_parts_returns_owned_fields() {
        let m = Message::new(7, String::from("bob"), "yo");
        let to_ptr = m.to().as_ptr();
        let (to, body) = m.into_parts();
        assert_eq!((to.as_str(), body.as_str()), ("bob", "yo"));
        assert_eq!(to.as_ptr(), to_ptr);
    }

    #[test]
    fn send_peek_len() {
        let mut ob = Outbox::new();
        assert!(ob.is_empty());
        assert!(ob.peek().is_none());
        ob.send(Message::new(1, "a", "x"));
        ob.send(Message::new(2, "b", "y"));
        assert_eq!(ob.len(), 2);
        assert_eq!(ob.peek().map(Message::id), Some(1));
    }

    #[test]
    fn find_mut_edits_in_place() {
        let mut ob = Outbox::new();
        ob.send(Message::new(1, "a", "teh"));
        if let Some(m) = ob.find_mut(1) {
            m.body.replace_range(.., "the");
        }
        assert_eq!(ob.peek().unwrap().body(), "the");
        assert!(ob.find_mut(99).is_none());
    }

    #[test]
    fn retract_preserves_order() {
        let mut ob = Outbox::new();
        for i in 1..=4 {
            ob.send(Message::new(i, "z", format!("m{i}")));
        }
        let m = ob.retract(2).unwrap();
        assert_eq!(m.body(), "m2");
        assert!(ob.retract(2).is_none());
        let ids: Vec<u64> = ob.queue.iter().map(Message::id).collect();
        assert_eq!(ids, [1, 3, 4]);
    }

    #[test]
    fn drain_moves_matching_messages() {
        let mut ob = Outbox::new();
        ob.send(Message::new(1, "ann", "1"));
        ob.send(Message::new(2, "bob", "2"));
        ob.send(Message::new(3, "ann", "3"));
        let body_ptr = ob.queue[2].body().as_ptr();
        let anns = ob.drain_to("ann");
        assert_eq!(anns.iter().map(Message::id).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(anns[1].body().as_ptr(), body_ptr, "moved, not cloned");
        assert_eq!(ob.len(), 1);
        assert_eq!(ob.peek().unwrap().to(), "bob");
        assert!(ob.drain_to("nobody").is_empty());
        assert_eq!(ob.len(), 1);
    }
}
