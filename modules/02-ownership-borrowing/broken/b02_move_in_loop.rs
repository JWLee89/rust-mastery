//! b02 — E0382: value moved in previous iteration of loop
//! Make it compile. The loop should print every line of `log` three times.
//! Run: rustc --edition 2024 --crate-type lib broken/b02_move_in_loop.rs
//! Hint: what does `for x in v` desugar to? (`IntoIterator::into_iter(v)`)

pub fn print_three_times(log: Vec<String>) {
    for _round in 0..3 {
        for line in log {
            println!("{line}");
        }
    }
}
