//! # ex12 — Observer pattern with `Weak`: subscribers that can just go away
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** an event bus that holds `Weak<dyn Observer>` handles. The bus must not keep
//! observers alive: when the last `Rc` to an observer is dropped, the bus prunes the dead
//! handle on its next `publish`. The bus is shared (`&self` API), and observers may subscribe
//! *new* observers while being notified without triggering a `BorrowMutError` panic.
//!
//! **Concepts:** `Rc::downgrade`, `Weak::upgrade` (returns `Option<Rc<T>>`), unsized coercion
//! `Weak<T>` → `Weak<dyn Trait>`, `Vec::retain`, re-entrancy: never call out to user code
//! while holding a `RefCell` guard. Snapshot first, release, then call.
//!
//! **Hints:**
//! 1. `subscribe<O: Observer + 'static>(&self, obs: &Rc<O>)`: `let w: Weak<O> = Rc::downgrade(obs);`
//!    then `self.subs.borrow_mut().push(w)`. The push coerces `Weak<O>` to `Weak<dyn Observer>`.
//! 2. `publish`: inside a short block, `retain` only the handles that still upgrade and collect
//!    the upgraded `Rc`s into a `Vec<Rc<dyn Observer>>`. Drop the guard. *Then* call `notify` on each.
//! 3. `live_count` counts the handles whose `strong_count() > 0`.
//!
//! **Run:** `cargo test -p m08-exercises ex12`

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

pub trait Observer {
    fn notify(&self, event: &str);
}

#[derive(Default)]
pub struct EventBus {
    subs: RefCell<Vec<Weak<dyn Observer>>>,
}

impl EventBus {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an observer *without* taking ownership of it.
    pub fn subscribe<O: Observer + 'static>(&self, obs: &Rc<O>) {
        // `Rc::downgrade` gives `Weak<O>`. Passing it to `push`, which expects
        // `Weak<dyn Observer>`, performs an unsized coercion: the pointer becomes fat
        // (data ptr + vtable ptr). Writing `let w: Weak<dyn Observer> = Rc::downgrade(obs)`
        // would NOT work: inference would pick `T = dyn Observer` for `downgrade` itself and
        // then demand an `&Rc<dyn Observer>` argument (E0308).
        let w: Weak<O> = Rc::downgrade(obs);
        self.subs.borrow_mut().push(w);
    }

    /// Sends `event` to every live observer and prunes dead ones.
    /// Returns how many observers were notified.
    pub fn publish(&self, event: &str) -> usize {
        // Phase 1: under the borrow, prune and snapshot strong handles.
        let live: Vec<Rc<dyn Observer>> = {
            let mut subs = self.subs.borrow_mut();
            let mut live = Vec::with_capacity(subs.len());
            subs.retain(|w| match w.upgrade() {
                Some(rc) => {
                    live.push(rc);
                    true
                }
                None => false,
            });
            live
        }; // guard dropped HERE, before any user code runs

        // Phase 2: call out. An observer may call `self.subscribe(..)` (needs `borrow_mut`)
        // and that's fine now. Observers subscribed during this publish see the next event.
        // Holding `live` also keeps every observer alive until all have been notified.
        for obs in &live {
            obs.notify(event);
        }
        live.len()
    }

    /// Number of subscribed observers that are still alive (without pruning).
    pub fn live_count(&self) -> usize {
        self.subs.borrow().iter().filter(|w| w.strong_count() > 0).count()
    }

    /// Number of stored handles, dead or alive (shows when pruning happened).
    pub fn handle_count(&self) -> usize {
        self.subs.borrow().len()
    }
}

/// Records every event it sees.
#[derive(Default)]
pub struct Recorder {
    pub seen: RefCell<Vec<String>>,
}

impl Observer for Recorder {
    fn notify(&self, event: &str) {
        self.seen.borrow_mut().push(event.to_string());
    }
}

/// Counts events.
#[derive(Default)]
pub struct Counter {
    pub n: Cell<usize>,
}

impl Observer for Counter {
    fn notify(&self, _event: &str) {
        self.n.set(self.n.get() + 1);
    }
}

/// On its first notification, subscribes a fresh `Recorder` to the bus (re-entrancy test).
/// Holds the bus *weakly* too, so it doesn't keep the bus alive.
pub struct Recruiter {
    pub bus: Weak<EventBus>,
    pub recruited: RefCell<Option<Rc<Recorder>>>,
}

impl Observer for Recruiter {
    fn notify(&self, _event: &str) {
        if self.recruited.borrow().is_some() {
            return;
        }
        if let Some(bus) = self.bus.upgrade() {
            let r = Rc::new(Recorder::default());
            bus.subscribe(&r); // re-entrant call into the bus during publish
            *self.recruited.borrow_mut() = Some(r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivers_to_all() {
        let bus = EventBus::new();
        let a = Rc::new(Recorder::default());
        let b = Rc::new(Counter::default());
        bus.subscribe(&a);
        bus.subscribe(&b);
        assert_eq!(bus.publish("x"), 2);
        assert_eq!(bus.publish("y"), 2);
        assert_eq!(*a.seen.borrow(), ["x", "y"]);
        assert_eq!(b.n.get(), 2);
    }

    #[test]
    fn bus_does_not_keep_observers_alive() {
        let bus = EventBus::new();
        let a = Rc::new(Counter::default());
        bus.subscribe(&a);
        assert_eq!(Rc::strong_count(&a), 1, "bus holds only a weak handle");
        assert_eq!(Rc::weak_count(&a), 1);
        drop(a);
        assert_eq!(bus.live_count(), 0);
        assert_eq!(bus.handle_count(), 1, "dead handle still stored until next publish");
        assert_eq!(bus.publish("x"), 0);
        assert_eq!(bus.handle_count(), 0, "pruned");
    }

    #[test]
    fn mixed_dead_and_alive() {
        let bus = EventBus::new();
        let keep = Rc::new(Counter::default());
        for _ in 0..3 {
            let temp = Rc::new(Counter::default());
            bus.subscribe(&temp);
        } // all temps die here
        bus.subscribe(&keep);
        assert_eq!(bus.live_count(), 1);
        assert_eq!(bus.publish("e"), 1);
        assert_eq!(keep.n.get(), 1);
        assert_eq!(bus.handle_count(), 1);
    }

    #[test]
    fn subscribe_during_publish_does_not_panic() {
        let bus = Rc::new(EventBus::new());
        let recruiter = Rc::new(Recruiter { bus: Rc::downgrade(&bus), recruited: RefCell::new(None) });
        bus.subscribe(&recruiter);
        assert_eq!(bus.publish("first"), 1);
        let recruit = recruiter.recruited.borrow().clone().expect("recruited");
        assert!(recruit.seen.borrow().is_empty(), "new subscriber misses the in-flight event");
        assert_eq!(bus.publish("second"), 2);
        assert_eq!(*recruit.seen.borrow(), ["second"]);
    }

    #[test]
    fn same_observer_twice_gets_two_notifications() {
        let bus = EventBus::new();
        let c = Rc::new(Counter::default());
        bus.subscribe(&c);
        bus.subscribe(&c);
        bus.publish("e");
        assert_eq!(c.n.get(), 2);
    }
}
