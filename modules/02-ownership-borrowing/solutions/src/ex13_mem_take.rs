//! # ex13 — Moving out from behind `&mut`: `take`, `replace`, `swap`, `Option::take` ★★★
//!
//! **Goal:** you hold `&mut self` and need to *own* a field's value (to return it, or
//! to transform it by value). `let x = self.field;` is E0507 — it would leave `self`
//! with a hole. The fix is always the same idea: **put something valid back**.
//!
//! ```text
//!  mem::take(&mut a)        -> returns a, leaves Default::default()   (needs T: Default)
//!  mem::replace(&mut a, b)  -> returns a, leaves b
//!  mem::swap(&mut a, &mut b)-> exchanges, returns nothing
//!  opt.take()               -> returns the Option, leaves None        (= mem::take on Option)
//!  opt.replace(v)           -> returns old Option, leaves Some(v)
//! ```
//!
//! **Concepts:** E0507, `Default`, moving an enum state out by value to compute the next
//! state (the "state machine by value" pattern), O(1) moves of heap-owning types.
//!
//! **Hints:**
//! 1. `LineBuffer::flush`: the lines Vec is handed to the caller wholesale — `mem::take`.
//!    Do not clone. The test checks the heap pointer is the one that was filled.
//! 2. `Conn::step`: `match std::mem::replace(&mut self.state, State::Closed) { .. }`
//!    gives you the old state *by value* so you can move its `String` into the new state.
//! 3. `Slot::swap_out` is `Option::replace`.
//!
//! Run: `cargo test -p m02-exercises ex13`

use std::mem;

/// Accumulates characters into lines.
#[derive(Debug, Default)]
pub struct LineBuffer {
    current: String,
    lines: Vec<String>,
}

impl LineBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append text; every `'\n'` finishes the current line (the `\n` is not stored).
    pub fn push_str(&mut self, text: &str) {
        for c in text.chars() {
            if c == '\n' {
                // Move the finished line into `lines`, leaving an empty String
                // (which does not allocate) in `current`. No clone, no realloc.
                self.lines.push(mem::take(&mut self.current));
            } else {
                self.current.push(c);
            }
        }
    }

    /// Hand over all completed lines, leaving the buffer with none. The partial
    /// current line stays.
    pub fn flush(&mut self) -> Vec<String> {
        mem::take(&mut self.lines)
    }

    /// Consume the buffer, returning every line including a non-empty partial one.
    pub fn finish(self) -> Vec<String> {
        // Taking `self` by value: we own the fields, so we can move them out freely
        // (destructuring is a partial move of each field — allowed on owned values).
        let LineBuffer { current, mut lines } = self;
        if !current.is_empty() {
            lines.push(current);
        }
        lines
    }

    pub fn pending(&self) -> &str {
        &self.current
    }
}

#[derive(Debug, PartialEq)]
pub enum State {
    Idle,
    Connecting { host: String },
    Connected { host: String, bytes: usize },
    Closed,
}

#[derive(Debug)]
pub struct Conn {
    pub state: State,
}

pub enum Event {
    Dial(String),
    Established,
    Data(usize),
    Hangup,
}

impl Conn {
    pub fn new() -> Self {
        Conn { state: State::Idle }
    }

    /// Advance the state machine. Invalid transitions leave the state unchanged.
    /// `Hangup` from any state goes to `Closed`. Must not clone the host String.
    pub fn step(&mut self, ev: Event) {
        // Take the old state by value (leaving a cheap placeholder) so we can move
        // `host` into the new variant instead of cloning it.
        let old = mem::replace(&mut self.state, State::Closed);
        self.state = match (old, ev) {
            (_, Event::Hangup) => State::Closed,
            (State::Idle, Event::Dial(host)) => State::Connecting { host },
            (State::Connecting { host }, Event::Established) => State::Connected { host, bytes: 0 },
            (State::Connected { host, bytes }, Event::Data(n)) => State::Connected {
                host,
                bytes: bytes + n,
            },
            // Invalid transition: put the old state back unchanged.
            (old, _) => old,
        };
    }

    /// The host, if currently connecting or connected.
    pub fn host(&self) -> Option<&str> {
        match &self.state {
            State::Connecting { host } | State::Connected { host, .. } => Some(host),
            _ => None,
        }
    }
}

impl Default for Conn {
    fn default() -> Self {
        Self::new()
    }
}

/// A single-item slot.
#[derive(Debug, Default)]
pub struct Slot {
    item: Option<String>,
}

impl Slot {
    pub fn put(&mut self, s: String) {
        self.item = Some(s);
    }
    /// Remove and return the item, leaving the slot empty.
    pub fn take(&mut self) -> Option<String> {
        self.item.take()
    }
    /// Put `s` in, returning whatever was there before.
    pub fn swap_out(&mut self, s: String) -> Option<String> {
        self.item.replace(s)
    }
    pub fn peek(&self) -> Option<&str> {
        // `as_deref` turns `&Option<String>` into `Option<&str>`.
        self.item.as_deref()
    }
}

/// Exchange the contents of two Strings without allocating.
pub fn swap_names(a: &mut String, b: &mut String) {
    mem::swap(a, b);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_buffer_splits_and_flushes() {
        let mut lb = LineBuffer::new();
        lb.push_str("hello\nwor");
        lb.push_str("ld\n\npartial");
        assert_eq!(lb.pending(), "partial");
        let lines = lb.flush();
        assert_eq!(lines, ["hello", "world", ""]);
        assert!(lb.flush().is_empty(), "flush leaves no lines behind");
        assert_eq!(lb.pending(), "partial");
        assert_eq!(lb.finish(), ["partial"]);
    }

    #[test]
    fn flush_moves_the_vec_without_copying() {
        let mut lb = LineBuffer::new();
        lb.push_str("a\nb\n");
        let ptr = lb.lines.as_ptr();
        let lines = lb.flush();
        assert_eq!(lines.as_ptr(), ptr, "same heap buffer handed over");
    }

    #[test]
    fn line_moves_without_copying() {
        let mut lb = LineBuffer::new();
        lb.push_str("some text");
        let ptr = lb.current.as_ptr();
        lb.push_str("\n");
        assert_eq!(lb.lines[0].as_ptr(), ptr);
    }

    #[test]
    fn finish_without_partial() {
        let mut lb = LineBuffer::new();
        lb.push_str("x\n");
        assert_eq!(lb.finish(), ["x"]);
        assert!(LineBuffer::new().finish().is_empty());
    }

    #[test]
    fn conn_happy_path() {
        let mut c = Conn::new();
        let host = String::from("example.com");
        let ptr = host.as_ptr();
        c.step(Event::Dial(host));
        assert_eq!(c.host(), Some("example.com"));
        c.step(Event::Established);
        c.step(Event::Data(10));
        c.step(Event::Data(5));
        assert_eq!(
            c.state,
            State::Connected { host: "example.com".into(), bytes: 15 }
        );
        assert_eq!(c.host().unwrap().as_ptr(), ptr, "host moved, never cloned");
        c.step(Event::Hangup);
        assert_eq!(c.state, State::Closed);
        assert_eq!(c.host(), None);
    }

    #[test]
    fn conn_invalid_transitions_are_ignored() {
        let mut c = Conn::new();
        c.step(Event::Established);
        assert_eq!(c.state, State::Idle);
        c.step(Event::Dial("h".into()));
        c.step(Event::Data(3));
        assert_eq!(c.state, State::Connecting { host: "h".into() });
        c.step(Event::Dial("other".into()));
        assert_eq!(c.host(), Some("h"));
        c.step(Event::Hangup);
        c.step(Event::Dial("again".into()));
        assert_eq!(c.state, State::Closed);
    }

    #[test]
    fn slot_ops() {
        let mut s = Slot::default();
        assert_eq!(s.take(), None);
        s.put("a".into());
        assert_eq!(s.peek(), Some("a"));
        assert_eq!(s.swap_out("b".into()), Some("a".into()));
        assert_eq!(s.take(), Some("b".into()));
        assert_eq!(s.peek(), None);
        assert_eq!(s.swap_out("c".into()), None);
    }

    #[test]
    fn swap_strings() {
        let mut a = String::from("left");
        let mut b = String::from("right");
        let (pa, pb) = (a.as_ptr(), b.as_ptr());
        swap_names(&mut a, &mut b);
        assert_eq!((a.as_str(), b.as_str()), ("right", "left"));
        assert_eq!((a.as_ptr(), b.as_ptr()), (pb, pa));
    }
}
