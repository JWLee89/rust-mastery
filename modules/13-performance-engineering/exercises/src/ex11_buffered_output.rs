//! # ex11 — `BufWriter`, locking, and formatting integers by hand
//!
//! **Difficulty:** ★★
//!
//! **Goal:** `println!` in a loop is a classic hidden cost: every call locks stdout, and stdout
//! is *line-buffered*, so every line becomes one `write(2)` system call (~1-5 µs each). For a
//! million lines that is seconds of pure overhead. Build a writer that *counts* the `write`
//! calls reaching the underlying sink, prove `BufWriter` collapses thousands of them into a
//! handful, and write integers into a byte buffer without the `fmt` machinery.
//!
//! **Concepts:** the `io::Write` trait (`write`, `flush`, provided `write_all`), generic
//! `W: Write` sinks (so tests use `Vec<u8>` and `main` uses `stdout().lock()`), `BufWriter`
//! and `into_inner`, `writeln!` on `io::Write`, digit extraction into a stack buffer.
//!
//! **Hints (progressive):**
//! 1. `CountingWriter::write`: increment `self.writes`, then delegate to `self.inner.write(buf)`.
//!    `flush` just delegates.
//! 2. `write_table`: `writeln!(out, "{i}\t{}", i * i)?` for each row. Generic over `W: Write`.
//! 3. `write_table_buffered`: wrap `inner` in `BufWriter::new`, call `write_table` on it, then
//!    `into_inner()` (which flushes) and map its error with `.map_err(|e| e.into_error())`.
//! 4. `push_u64`: fill a `[u8; 20]` from the *end* with `b'0' + (n % 10) as u8`, then
//!    `extend_from_slice` the used tail. Remember `0`.
//!
//! **Run:** `cargo test -p m13-exercises ex11`
//! **Bench:** `cargo test --release -p m13-exercises ex11 -- --ignored --nocapture`

use std::io::{self, BufWriter, Write};

/// Wraps a writer and counts how many times `write` is called on it.
#[derive(Debug, Default)]
pub struct CountingWriter<W> {
    pub inner: W,
    pub writes: usize,
}

impl<W: Write> CountingWriter<W> {
    pub fn new(inner: W) -> Self {
        Self { inner, writes: 0 }
    }
}

impl<W: Write> Write for CountingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        todo!()
    }

    fn flush(&mut self) -> io::Result<()> {
        todo!()
    }
}

/// Write rows `"{i}\t{i*i}\n"` for `i in 0..n` to `out`.
pub fn write_table<W: Write>(out: &mut W, n: u64) -> io::Result<()> {
    todo!()
}

/// Same output as `write_table`, but through a `BufWriter`; returns the inner writer.
pub fn write_table_buffered<W: Write>(inner: W, n: u64) -> io::Result<W> {
    todo!()
}

/// Append the decimal representation of `n` to `buf`, without `format!`/`write!`.
pub fn push_u64(buf: &mut Vec<u8>, mut n: u64) {
    todo!()
}

/// Same output as `write_table`, built in one `Vec<u8>` with `push_u64`, then written with a
/// single `write_all`.
pub fn write_table_manual<W: Write>(out: &mut W, n: u64) -> io::Result<()> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expected(n: u64) -> String {
        (0..n).map(|i| format!("{i}\t{}\n", i * i)).collect()
    }

    #[test]
    fn counting_writer_counts_and_forwards() {
        let mut w = CountingWriter::new(Vec::new());
        w.write_all(b"abc").unwrap();
        w.write_all(b"").unwrap();
        w.write_all(b"de").unwrap();
        w.flush().unwrap();
        assert_eq!(w.inner, b"abcde");
        assert_eq!(w.writes, 2, "write_all of an empty buffer makes no write call");
    }

    #[test]
    fn table_output_is_correct() {
        let mut v = Vec::new();
        write_table(&mut v, 4).unwrap();
        assert_eq!(String::from_utf8(v).unwrap(), "0\t0\n1\t1\n2\t4\n3\t9\n");
        let mut v = Vec::new();
        write_table(&mut v, 0).unwrap();
        assert!(v.is_empty());
    }

    #[test]
    fn unbuffered_makes_at_least_one_write_per_line() {
        let mut w = CountingWriter::new(Vec::new());
        write_table(&mut w, 10_000).unwrap();
        assert!(w.writes >= 10_000, "only {} writes", w.writes);
        assert_eq!(String::from_utf8(w.inner).unwrap(), expected(10_000));
    }

    #[test]
    fn buffered_collapses_writes() {
        let w = write_table_buffered(CountingWriter::new(Vec::new()), 10_000).unwrap();
        // ~150 KB of output / 8 KiB buffer ≈ 20 writes.
        assert!(w.writes <= 40, "{} writes", w.writes);
        assert_eq!(String::from_utf8(w.inner).unwrap(), expected(10_000));
    }

    #[test]
    fn buffered_flushes_small_output() {
        let w = write_table_buffered(CountingWriter::new(Vec::new()), 3).unwrap();
        assert_eq!(w.writes, 1);
        assert_eq!(w.inner, b"0\t0\n1\t1\n2\t4\n");
    }

    #[test]
    fn push_u64_matches_to_string() {
        let mut buf = Vec::new();
        for n in [0, 1, 9, 10, 99, 100, 12345, 1 << 40, u64::MAX - 1, u64::MAX] {
            buf.clear();
            push_u64(&mut buf, n);
            assert_eq!(buf, n.to_string().as_bytes(), "{n}");
        }
        buf.clear();
        push_u64(&mut buf, 7);
        push_u64(&mut buf, 42);
        assert_eq!(buf, b"742", "appends, does not overwrite");
    }

    #[test]
    fn manual_table_is_one_write() {
        let mut w = CountingWriter::new(Vec::new());
        write_table_manual(&mut w, 1_000).unwrap();
        assert_eq!(w.writes, 1);
        assert_eq!(String::from_utf8(w.inner).unwrap(), expected(1_000));
    }

    #[test]
    #[ignore]
    fn bench_output() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        // In memory (a Vec is itself a buffer, so this measures formatting cost only):
        let mut v = Vec::with_capacity(2 << 20);
        bench("ex11 write_table -> Vec (fmt)", 20, || {
            v.clear();
            write_table(&mut v, black_box(100_000)).unwrap();
            v.len()
        });
        bench("ex11 write_table_manual -> Vec", 20, || {
            v.clear();
            write_table_manual(&mut v, black_box(100_000)).unwrap();
            v.len()
        });
        // The real thing, to a file (a syscall per write):
        let path = std::env::temp_dir().join("m13_ex11_bench.txt");
        bench("ex11 file, unbuffered (slow!)", 3, || {
            let mut f = std::fs::File::create(&path).unwrap();
            write_table(&mut f, 100_000).unwrap();
        });
        bench("ex11 file, BufWriter", 10, || {
            let f = std::fs::File::create(&path).unwrap();
            write_table_buffered(f, 100_000).unwrap();
        });
        bench("ex11 file, manual + one write_all", 10, || {
            let mut f = std::fs::File::create(&path).unwrap();
            write_table_manual(&mut f, 100_000).unwrap();
        });
        let _ = std::fs::remove_file(path);
    }
}
