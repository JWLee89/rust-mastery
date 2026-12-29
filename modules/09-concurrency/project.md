# Module 09 project: `pgrep` — a parallel grep with a hand-built work queue

You will build a command-line tool that searches a directory tree for a pattern using a fixed
set of worker threads, **using only std** (no rayon, no crossbeam, no walkdir, no regex crate).
Every concurrency primitive it needs you build or wire up yourself: a bounded work queue
(Mutex + Condvar), a thread pool, atomic statistics with padded counters, a results channel with
backpressure, and clean cancellation. It is small enough to finish in about 5 sessions of
1–2 hours and real enough that you'll use it.

```text
                 +-------------+     bounded queue of paths      +-----------+
  root dir ----> |  walker(s)  | ==============================> | worker 0  | --+
                 | (discovers  |   (Mutex<VecDeque> + 2 Condvar)  | worker 1  | --+--> sync_channel<Match>
                 |  dirs/files)|                                  | worker N  | --+        |
                 +-------------+                                  +-----------+           v
                        ^                                              |             printer thread
                        +--------- new subdirectories pushed back -----+             (ordered output
                                                                                      per file)
            shared: Stats { files, bytes, matches, errors }  (CachePadded atomics, Relaxed)
            shared: cancel flag (AtomicBool, Release/Acquire) + "done" detection
```

## Requirements

**Functional**

1. `pgrep [OPTIONS] <PATTERN> <PATH>`: recursively search all regular files under `PATH` for
   lines containing `PATTERN` (plain substring; `-i` for ASCII case-insensitive).
2. Output `path:line_number:line` for each match. Lines from the **same file** must appear
   together and in line order (no interleaving of a file's matches with another file's).
3. `-j N` sets the number of worker threads (default: `thread::available_parallelism()`).
4. `-m N` stops the whole search after N total matches (cancellation: all threads stop promptly,
   the program exits cleanly without leaking or hanging threads).
5. `--stats` prints at the end: files scanned, bytes read, matches, unreadable files, elapsed
   time, and per-worker file counts.
6. Binary files (a NUL byte in the first 8 KiB) are skipped. Unreadable files and directories
   are counted as errors and reported on stderr, not fatal.
7. Symlinks are not followed (avoid cycles).

**Concurrency design constraints** (the point of the exercise)

- The directory traversal is itself parallel: workers that open a directory push its entries
  back into the shared work queue. You must therefore solve **termination detection**: the
  search is done when the queue is empty *and* no worker is processing an item (an "in-flight"
  counter updated under the same lock as the queue, or an atomic with a careful argument).
- The work queue is **bounded** (e.g. 1024 entries). Think about what happens when a worker
  that wants to push subdirectories finds the queue full while every other worker is also
  blocked pushing: design it so this cannot deadlock (hint: a worker may process an item
  itself instead of blocking, or the queue can have a separate unbounded overflow owned by the
  pusher; document your choice and why).
- Matches flow to a single printer thread over a `sync_channel` (backpressure: a slow terminal
  slows the workers instead of buffering unbounded memory). Send one message per *file*
  (`Vec<Match>`), not per line.
- Statistics are lock-free: `CachePadded<AtomicU64>` counters (your ex09), one shard per worker
  for the hot counters, summed at the end.
- Cancellation (`-m`, or the printer's stdout closing with a broken pipe, e.g. `pgrep x . | head`)
  uses one `AtomicBool`; workers check it between files and between chunks of a large file.
  Write down which orderings you use and why.
- No `unsafe`. No `sleep`-based polling for coordination (sleeping in tests to create
  contention is fine).

## Milestones

1. **Sequential baseline (session 1).** Argument parsing by hand (`std::env::args`), recursive
   walk with `std::fs::read_dir`, line search with `BufRead::lines` (or reading the whole file
   and splitting on `b'\n'`), output format, binary detection. Write integration tests that
   build a temp directory tree under `std::env::temp_dir()` and compare output. Time it on a
   big tree (your `~/.cargo/registry/src` is a good test corpus).
2. **Work queue + fixed workers (session 2).** Bring your `BoundedQueue` (ex12) and run N
   workers that pop *file* paths produced by a single walker thread. Results go to a printer
   thread via `sync_channel`. Verify output equals the sequential version after sorting.
3. **Parallel traversal + termination (session 3).** Workers push subdirectory entries back into
   the queue. Implement termination detection and the no-deadlock rule for a full queue. Add a
   stress test: a tree with 10 000 tiny files in nested directories, run 50 times with `-j 1`,
   `-j 2`, `-j 16`, asserting identical (sorted) output and no hangs (wrap each run in a timeout
   using a channel `recv_timeout`).
4. **Stats and cancellation (session 4).** Padded sharded counters, `--stats`, `-m N`,
   broken-pipe handling (`io::ErrorKind::BrokenPipe` on stdout => set cancel flag, exit 0).
   Test that `-m 1` on a large tree returns quickly and that all threads have been joined
   before `main` returns.
5. **Measure and tune (session 5).** Compare `-j 1..=16` on a warm cache; plot (or tabulate)
   wall time vs threads and explain the curve (Amdahl, I/O bound vs CPU bound, contention on the
   queue lock). Try at least one optimization and measure it: batching (pop up to K paths per
   lock acquisition), larger read buffers, `memchr`-style search with `windows()` vs naive
   search, or reusing a per-worker `Vec<u8>` buffer.

## Acceptance criteria

- `cargo clippy --all-targets -- -D warnings` is clean; there is no `unsafe` in the project.
- For any tree, `pgrep -j N pat dir | sort` is identical for every N in {1, 2, 4, 16}, and
  identical to `grep -rn --binary-files=without-match pat dir | sort` on files without
  unusual encodings (document any differences you accept).
- Each file's matches are contiguous and in line order in the raw (unsorted) output.
- The 10 000-file stress test passes 50 consecutive times at `-j 16` with no hang.
- `pgrep -m 1 <common-pattern> ~` exits in well under a second on a warm cache, with all
  threads joined (assert it in a test via a counter of live workers that must reach 0).
- `pgrep pat bigdir | head -1` exits promptly with status 0 and no panic message.
- A `DESIGN.md` (in your project, not here) of at most one page explains: the termination
  detection argument, why the bounded queue can't deadlock, each atomic ordering used, and the
  measured speedup table from milestone 5.

## Stretch goals

1. **Work stealing.** Replace the single shared queue with one deque per worker
   (`Mutex<VecDeque<PathBuf>>` each); a worker pops from the back of its own deque and, when
   empty, steals from the front of a random victim's. Measure against the shared queue at 16
   threads.
2. **Spinlock vs Mutex.** Swap your ex11 `SpinLock` in for the queue's `Mutex` (keeping the
   Condvar logic replaced by parking), measure at 2, 8 and 16 threads, and explain the result.
3. **Ordered output across files.** Print files in the order the sequential walk would visit
   them (sorted directory entries), while still searching in parallel. (Hint: assign sequence
   numbers and have the printer hold a reordering buffer, a `BTreeMap<u64, Vec<Match>>`; bound
   its size with backpressure.)
4. **Model-check the queue.** Put your bounded queue in a separate crate and test it with `loom`
   (a dev-dependency is fine for this stretch goal), or run the unit tests under
   `cargo +nightly miri test`.
5. **Compare with rayon.** In a separate branch, rewrite the search with `rayon` and the `ignore`
   crate's parallel walker; compare code size and performance and write down what rayon's work
   stealing does that your design doesn't.
