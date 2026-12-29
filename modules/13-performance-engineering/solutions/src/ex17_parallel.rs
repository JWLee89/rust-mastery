//! # ex17 — Data parallelism with scoped threads (what rayon does for you)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** once the single-threaded code is good, use the other cores. `std::thread::scope`
//! lets threads borrow from the caller's stack (no `Arc`, no `'static`), so the classic
//! split → work → combine pattern is a few lines. Implement a parallel sum, a parallel in-place
//! map, and a map-reduce word count that splits text only at whitespace.
//!
//! **Concepts:** `thread::scope`, `chunks` / `chunks_mut` to hand each thread a disjoint piece,
//! per-thread local accumulators (no shared counter, no false sharing), joining handles to
//! combine results, `available_parallelism`, Amdahl again (the combine step is serial).
//!
//! **Hints (progressive):**
//! 1. `threads.max(1)`; chunk length = `data.len().div_ceil(threads).max(1)` (the `.max(1)`
//!    matters: `chunks(0)` panics).
//! 2. `parallel_sum`: inside `thread::scope(|s| { ... })`, spawn one thread per chunk, each
//!    returning `chunk.iter().sum::<u64>()`; collect the `ScopedJoinHandle`s into a `Vec` first
//!    (so all threads start), then `join().unwrap()` and sum.
//! 3. `parallel_map_in_place`: `data.chunks_mut(len)`; each thread gets an exclusive `&mut [f64]`.
//!    `f` must be `Fn(f64) -> f64 + Sync` because all threads share `&f`.
//! 4. `split_at_whitespace`: aim for cut points at `i * len / n`, then move each cut forward to
//!    the next ASCII whitespace byte so no word is split. Skip empty pieces.
//! 5. `parallel_word_freq`: each thread builds its own `HashMap<&str, usize>`; merge them at the
//!    end on the calling thread.
//!
//! **Run:** `cargo test -p m13-exercises ex17`
//! **Bench:** `cargo test --release -p m13-exercises ex17 -- --ignored --nocapture`

use std::collections::HashMap;
use std::thread;

/// Sum of `data` using up to `threads` threads (0 is treated as 1).
pub fn parallel_sum(data: &[u64], threads: usize) -> u64 {
    let threads = threads.max(1);
    let chunk = data.len().div_ceil(threads).max(1);
    thread::scope(|s| {
        // Collect first: a lazy `map(spawn).map(join)` would spawn and join one at a time,
        // running everything sequentially.
        let handles: Vec<_> = data
            .chunks(chunk)
            .map(|c| s.spawn(move || c.iter().sum::<u64>()))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    })
}

/// Apply `f` to every element in place, using up to `threads` threads.
pub fn parallel_map_in_place<F>(data: &mut [f64], threads: usize, f: F)
where
    F: Fn(f64) -> f64 + Sync,
{
    let threads = threads.max(1);
    let chunk = data.len().div_ceil(threads).max(1);
    let f = &f; // each thread captures a shared reference (needs F: Sync)
    thread::scope(|s| {
        for c in data.chunks_mut(chunk) {
            // Disjoint &mut chunks: the borrow checker proves there is no data race.
            s.spawn(move || {
                for x in c {
                    *x = f(*x);
                }
            });
        }
        // Scoped threads are joined automatically when the scope ends.
    });
}

/// Split `text` into at most `n` (n ≥ 1) non-empty pieces, cutting only at ASCII whitespace, so
/// that the concatenation of pieces equals `text` and no word straddles two pieces.
pub fn split_at_whitespace(text: &str, n: usize) -> Vec<&str> {
    let n = n.max(1);
    let bytes = text.as_bytes();
    let mut pieces = Vec::with_capacity(n);
    let mut start = 0;
    for i in 1..=n {
        let mut end = if i == n { bytes.len() } else { (i * bytes.len() / n).max(start) };
        // Advance to a whitespace byte (or the end). ASCII whitespace is never inside a
        // multi-byte UTF-8 sequence, so `end` is always a char boundary.
        while end < bytes.len() && !bytes[end].is_ascii_whitespace() {
            end += 1;
        }
        if end > start {
            pieces.push(&text[start..end]);
            start = end;
        }
    }
    pieces
}

/// Word frequencies (split on ASCII whitespace) computed by `threads` threads, map-reduce style.
pub fn parallel_word_freq(text: &str, threads: usize) -> HashMap<&str, usize> {
    let pieces = split_at_whitespace(text, threads);
    let partials: Vec<HashMap<&str, usize>> = thread::scope(|s| {
        let handles: Vec<_> = pieces
            .iter()
            .map(|&p| {
                s.spawn(move || {
                    // Thread-local map: no locks, no contention, no cache-line ping-pong.
                    let mut m = HashMap::new();
                    for w in p.split_ascii_whitespace() {
                        *m.entry(w).or_insert(0) += 1;
                    }
                    m
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    // Reduce (serial: this is the Amdahl part): merge every other map into the first one.
    let mut partials = partials.into_iter();
    let mut total = partials.next().unwrap_or_default();
    for m in partials {
        for (w, c) in m {
            *total.entry(w).or_insert(0) += c;
        }
    }
    total
}

// Alternative approaches:
// - rayon: `data.par_iter().sum()`, `data.par_iter_mut().for_each(..)`, and
//   `par_iter().fold(HashMap::new, ..).reduce(HashMap::new, merge)` replace all of the above,
//   with work stealing (good load balance when chunks have uneven cost) and a reused thread
//   pool (spawning an OS thread costs on the order of 10 µs or more; fine for big jobs, terrible for tiny ones).
// - Never share one `AtomicU64` or `Mutex<HashMap>` that every thread hits per element: the
//   cache line holding it bounces between cores and you can end up slower than one thread.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sum_matches_serial_for_all_thread_counts() {
        let data: Vec<u64> = (1..=10_001).collect();
        let want: u64 = data.iter().sum();
        for t in 0..=17 {
            assert_eq!(parallel_sum(&data, t), want, "threads = {t}");
        }
        assert_eq!(parallel_sum(&[], 4), 0);
        assert_eq!(parallel_sum(&[5], 8), 5, "more threads than elements");
    }

    #[test]
    fn map_in_place() {
        let mut v: Vec<f64> = (0..1_000).map(f64::from).collect();
        parallel_map_in_place(&mut v, 7, |x| x * 2.0 + 1.0);
        assert!(v.iter().enumerate().all(|(i, &x)| x == i as f64 * 2.0 + 1.0));
        let mut e: Vec<f64> = vec![];
        parallel_map_in_place(&mut e, 3, |x| x);
        let mut one = vec![3.0];
        parallel_map_in_place(&mut one, 0, f64::sqrt);
        assert!((one[0] - 3f64.sqrt()).abs() < 1e-12);
    }

    #[test]
    fn map_in_place_can_capture_environment() {
        let scale = 10.0; // borrowed by the closure, shared across threads
        let mut v = vec![1.0; 100];
        parallel_map_in_place(&mut v, 4, |x| x * scale);
        assert!(v.iter().all(|&x| x == 10.0));
    }

    #[test]
    fn split_never_cuts_words() {
        let text = "alpha beta  gamma\ndelta epsilon zeta eta theta";
        for n in 0..=20 {
            let pieces = split_at_whitespace(text, n);
            assert!(pieces.len() <= n.max(1), "n = {n}");
            assert!(pieces.iter().all(|p| !p.is_empty()));
            assert_eq!(pieces.concat(), text, "n = {n}");
            let words: Vec<&str> = pieces.iter().flat_map(|p| p.split_ascii_whitespace()).collect();
            assert_eq!(words, text.split_ascii_whitespace().collect::<Vec<_>>(), "n = {n}");
        }
    }

    #[test]
    fn split_edge_cases() {
        assert!(split_at_whitespace("", 4).is_empty());
        assert_eq!(split_at_whitespace("oneword", 4), vec!["oneword"]);
        assert_eq!(split_at_whitespace("héllo wörld ünïcode", 3).concat(), "héllo wörld ünïcode");
    }

    #[test]
    fn word_freq_matches_serial() {
        let text = "the cat the dog the end cat\n".repeat(500);
        let mut serial: HashMap<&str, usize> = HashMap::new();
        for w in text.split_ascii_whitespace() {
            *serial.entry(w).or_insert(0) += 1;
        }
        for t in [0, 1, 2, 3, 8, 64] {
            assert_eq!(parallel_word_freq(&text, t), serial, "threads = {t}");
        }
        assert!(parallel_word_freq("", 4).is_empty());
    }

    #[test]
    #[ignore]
    fn bench_parallel() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        let cores = thread::available_parallelism().map_or(4, |n| n.get());
        println!("available_parallelism = {cores}");
        let data: Vec<u64> = (0..(1u64 << 24)).collect();
        bench("ex17 serial sum (16M)", 20, || black_box(&data).iter().sum::<u64>());
        for t in [2, cores] {
            bench(&format!("ex17 parallel_sum t={t}"), 20, || parallel_sum(black_box(&data), t));
        }
        let small: Vec<u64> = (0..1_000).collect();
        bench("ex17 serial sum (1k)", 50, || black_box(&small).iter().sum::<u64>());
        bench("ex17 parallel_sum (1k) — spawn cost dominates", 50, || parallel_sum(black_box(&small), cores));
        let text = "lorem ipsum dolor sit amet consectetur adipiscing elit ".repeat(100_000);
        bench("ex17 word_freq t=1", 10, || parallel_word_freq(black_box(&text), 1).len());
        bench(&format!("ex17 word_freq t={cores}"), 10, || parallel_word_freq(black_box(&text), cores).len());
    }
}
