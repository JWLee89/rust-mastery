//! b02 fixed. `Rc` uses a non-atomic reference count, so two threads cloning/dropping it
//! at once would corrupt the count: `Rc<T>` is `!Send`, and `thread::spawn` requires
//! `F: Send`. `RefCell` is `!Sync` (its borrow flag is not atomic either).
//! `Arc<Mutex<T>>` is the thread-safe pair: atomic refcount + a real lock.
//!
//! Alternative: for a hot store, shard it (`Vec<Mutex<HashMap>>` indexed by key hash) or
//! give one thread ownership and talk to it over channels (the actor model).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;

pub fn serve(connections: Vec<(String, String)>) -> usize {
    let store: Arc<Mutex<HashMap<String, String>>> = Arc::new(Mutex::new(HashMap::new()));
    let mut handles = Vec::new();
    for (k, v) in connections {
        let store = Arc::clone(&store);
        handles.push(thread::spawn(move || {
            store.lock().unwrap().insert(k, v);
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    store.lock().unwrap().len()
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_writes_land() {
        let conns = (0..8).map(|i| (format!("k{i}"), i.to_string())).collect();
        assert_eq!(super::serve(conns), 8);
    }
}
