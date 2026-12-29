// Make it compile: sum a slice using 4 threads.
// Run: rustc --edition 2024 --crate-type lib broken/b04_spawn_borrows_slice.rs
// Expected error: E0521 (borrowed data escapes outside of function): `std::thread::spawn`
// requires a 'static closure, but each chunk borrows `data`.
// Goal: no Arc, no copying the data into Vecs per thread. Use the right std API.

use std::thread;

pub fn parallel_sum(data: &[u64]) -> u64 {
    let chunk = data.len().div_ceil(4).max(1);
    let handles: Vec<_> = data
        .chunks(chunk)
        .map(|c| thread::spawn(move || c.iter().sum::<u64>()))
        .collect();
    handles.into_iter().map(|h| h.join().unwrap()).sum()
}
