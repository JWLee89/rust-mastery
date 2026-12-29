//! b08 — a connection thread borrowing the server's route table (E0373)
//!
//! Task: make this compile while still handling each connection on its own thread.
//! Run:  rustc --edition 2024 --crate-type lib broken/b08_spawn_borrows_routes.rs
//!
//! Hint 1: `thread::spawn` requires `'static`: the thread may outlive `serve`'s stack frame,
//!         and with it `routes`.
//! Hint 2: Share ownership (`Arc<Vec<..>>`, clone the Arc per connection), or use
//!         `thread::scope` if all connections finish before `serve` returns.

use std::thread;

fn handle(conn: u32, routes: &[(String, String)]) -> usize {
    routes.len() + conn as usize
}

pub fn serve(connections: Vec<u32>) {
    let routes: Vec<(String, String)> = vec![("/".into(), "index".into())];
    let mut handles = Vec::new();
    for conn in connections {
        handles.push(thread::spawn(|| handle(conn, &routes)));
    }
    for h in handles {
        h.join().unwrap();
    }
}
