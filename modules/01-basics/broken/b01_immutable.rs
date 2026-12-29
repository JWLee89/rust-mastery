// Make it compile (E0384). Do not delete the reassignment; fix the *binding*.
// Then ask: would shadowing (`let total = ...`) work here too? Why not inside the loop?
// Run: rustc --edition 2024 --crate-type lib broken/b01_immutable.rs

pub fn sum_to(n: u32) -> u32 {
    let total = 0;
    for i in 1..=n {
        total += i;
    }
    total
}
