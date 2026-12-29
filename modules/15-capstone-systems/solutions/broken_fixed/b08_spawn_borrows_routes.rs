//! b08 fixed. `thread::spawn` demands `F: 'static` because the new thread may outlive the
//! function that spawned it; a closure borrowing the local `routes` (and `conn`) cannot
//! promise that (E0373). Two fixes:
//!
//! 1. `serve_arc`: shared ownership. Each thread holds an `Arc` clone; the route table lives
//!    until the last thread drops it. Right for a long-running server.
//! 2. `serve_scoped`: `thread::scope` guarantees all threads are joined before the scope
//!    ends, so borrowing locals is allowed. Right for fork-join work.

use std::sync::Arc;
use std::thread;

fn handle(conn: u32, routes: &[(String, String)]) -> usize {
    routes.len() + conn as usize
}

pub fn serve_arc(connections: Vec<u32>) -> Vec<usize> {
    let routes: Arc<Vec<(String, String)>> = Arc::new(vec![("/".into(), "index".into())]);
    let handles: Vec<_> = connections
        .into_iter()
        .map(|conn| {
            let routes = Arc::clone(&routes);
            thread::spawn(move || handle(conn, &routes))
        })
        .collect();
    handles.into_iter().map(|h| h.join().unwrap()).collect()
}

pub fn serve_scoped(connections: Vec<u32>) -> Vec<usize> {
    let routes: Vec<(String, String)> = vec![("/".into(), "index".into())];
    // Even inside a scope, `conn` is a per-iteration local of the `map` closure, so the
    // spawned closure must *own* it (`move`). Re-binding `routes` as a reference first means
    // `move` copies the `&Vec`, not the Vec itself: all threads share one table.
    let routes = &routes;
    thread::scope(|s| {
        let handles: Vec<_> = connections
            .iter()
            .map(|&conn| s.spawn(move || handle(conn, routes)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_work() {
        assert_eq!(super::serve_arc(vec![1, 2]), vec![2, 3]);
        assert_eq!(super::serve_scoped(vec![1, 2]), vec![2, 3]);
    }
}
