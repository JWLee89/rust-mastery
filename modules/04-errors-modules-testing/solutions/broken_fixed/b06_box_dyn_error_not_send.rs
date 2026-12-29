// FIXED: add `Send + Sync` to the trait object. `thread::spawn` requires the
// closure's return value to be `Send` because it's handed to another thread
// through `JoinHandle::join`. `Sync` isn't strictly needed here, but it's the
// conventional alias (it lets the error live in an `Arc` and matches
// `anyhow::Error`'s guarantees).

use std::error::Error;
use std::thread;

pub type BoxError = Box<dyn Error + Send + Sync + 'static>;

fn work(input: &str) -> Result<u32, BoxError> {
    Ok(input.trim().parse::<u32>()?)
}

pub fn run_in_background(input: String) -> Result<u32, BoxError> {
    let handle = thread::spawn(move || work(&input));
    handle.join().expect("worker thread panicked")
}
