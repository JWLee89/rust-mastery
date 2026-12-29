//! b01 fixed. Cause: `Rc`'s refcount is a non-atomic `Cell<usize>`; clones living on two
//! threads would race on it, so `Rc: !Send` and `thread::spawn` requires `F: Send`.
//! Fix: `Arc` (atomic refcount). Even better here: `thread::scope` + `&[String]`, no
//! refcounting at all (see the second function).
use std::sync::Arc;
use std::thread;

pub fn total_len(config: Vec<String>) -> usize {
    let shared = Arc::new(config);
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let c = Arc::clone(&shared);
            thread::spawn(move || c.iter().map(String::len).sum::<usize>())
        })
        .collect();
    handles.into_iter().map(|h| h.join().unwrap()).sum()
}

pub fn total_len_scoped(config: &[String]) -> usize {
    thread::scope(|s| {
        let handles: Vec<_> = (0..4)
            .map(|_| s.spawn(|| config.iter().map(String::len).sum::<usize>()))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn same_answer() {
        let cfg = vec!["ab".to_string(), "cde".to_string()];
        assert_eq!(super::total_len(cfg.clone()), 20);
        assert_eq!(super::total_len_scoped(&cfg), 20);
    }
}
