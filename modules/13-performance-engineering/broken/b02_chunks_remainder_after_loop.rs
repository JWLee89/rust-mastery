// Make it compile: a dot product with chunks_exact that handles the tail.
// Run: rustc --edition 2024 --crate-type lib broken/b02_chunks_remainder_after_loop.rs
// Expected error: E0382 (borrow of moved value: `ca`)
// Goal: fix it WITHOUT recomputing the chunks or adding a bounds-checked index loop. Then
// rewrite it with `as_chunks::<4>()` and notice the problem cannot occur there. Why?

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    let ca = a.chunks_exact(4);
    let cb = b.chunks_exact(4);
    let mut acc = [0.0f32; 4];
    for (x, y) in ca.zip(cb) {
        for i in 0..4 {
            acc[i] += x[i] * y[i];
        }
    }
    let tail: f32 = ca.remainder().iter().zip(cb.remainder()).map(|(x, y)| x * y).sum();
    acc.iter().sum::<f32>() + tail
}
