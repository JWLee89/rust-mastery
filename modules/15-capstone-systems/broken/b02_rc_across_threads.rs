//! b02 — sharing a store across connection threads with `Rc<RefCell<..>>` (E0277)
//!
//! Task: make this compile so every connection thread shares ONE store.
//! Run:  rustc --edition 2024 --crate-type lib broken/b02_rc_across_threads.rs
//!
//! Hint 1: Read the error: which trait is missing, and for which type?
//! Hint 2: `Rc` -> `Arc` (atomic refcount), `RefCell` -> `Mutex` (a lock that is `Sync`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::thread;

pub fn serve(connections: Vec<(String, String)>) -> usize {
    let store: Rc<RefCell<HashMap<String, String>>> = Rc::new(RefCell::new(HashMap::new()));
    let mut handles = Vec::new();
    for (k, v) in connections {
        let store = Rc::clone(&store);
        handles.push(thread::spawn(move || {
            store.borrow_mut().insert(k, v);
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    store.borrow().len()
}
