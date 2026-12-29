// Make it compile: spawn a task that reads a config string.
// Run: rustc --edition 2024 --crate-type lib broken/b06_spawn_borrows_local.rs
// Expected error: E0373 (async block may outlive the current function, but it borrows `config`)
// `spawn` stands in for `tokio::spawn`/`std::thread::spawn`: the task may outlive this frame.
// Goal: fix it so the task owns what it needs. If many tasks need the same config, what then?

use std::future::Future;

fn spawn<F: Future + Send + 'static>(f: F) -> F {
    f
}

pub fn start() -> impl Future<Output = usize> {
    let config = String::from("port=8080");
    spawn(async { config.len() })
}
