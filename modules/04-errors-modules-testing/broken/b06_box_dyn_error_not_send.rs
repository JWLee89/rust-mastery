// Make it compile: `Box<dyn Error>` is NOT `Send`, so it cannot cross threads.
//
// Run: rustc --edition 2024 --crate-type lib broken/b06_box_dyn_error_not_send.rs
// Expected error: E0277 "`dyn std::error::Error` cannot be sent between threads safely"
// Fix: change ONLY the error type alias.

use std::error::Error;
use std::thread;

pub type BoxError = Box<dyn Error>;

fn work(input: &str) -> Result<u32, BoxError> {
    Ok(input.trim().parse::<u32>()?)
}

pub fn run_in_background(input: String) -> Result<u32, BoxError> {
    let handle = thread::spawn(move || work(&input));
    handle.join().expect("worker thread panicked")
}
