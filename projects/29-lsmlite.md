# Project 29 — `lsmlite`: a log-structured merge-tree key-value store

Build the storage engine design behind LevelDB, RocksDB and Cassandra: every write goes to a **write-ahead log** and an in-memory sorted **memtable**; when the memtable is big it is flushed to an immutable, sorted **SSTable** file with a sparse index and a **Bloom filter**; background-style **compaction** merges tables with a k-way merge over a `BinaryHeap`; deletes are **tombstones**. You will also write the crash-recovery tests that decide whether you may call it a database.

Why this is a good vehicle: it is a tour of `std::io` (generic `Read`/`Write`/`Seek`, buffering, durability), binary encoding, bit manipulation, `Ord`-driven data structures, iterator adaptors written by hand, RAII with `Drop`, and API design for a type that owns files. It differs from the Bitcask capstone in [module 15](../modules/15-capstone-systems/project.md): there the whole key index lives in RAM; here the data is *ordered on disk* and larger than memory is the design point.

**Difficulty:** ★★★★☆  **Estimated time:** 25–35 hours over 3–4 weeks  **Std only.**

**Prerequisites:** [04 errors, modules, testing](../modules/04-errors-modules-testing/README.md), [05 collections, iterators, closures](../modules/05-collections-iterators-closures/README.md), [06 traits, generics](../modules/06-traits-generics/README.md), [08 smart pointers](../modules/08-smart-pointers-interior-mutability/README.md) (for `Drop`). Module [13 performance](../modules/13-performance-engineering/README.md) for milestone M8, module [14 API design](../modules/14-idioms-api-design/README.md) for M7.

---

## What you will learn

| Rust concept | Where it bites in this project | Question you must answer afterward |
|---|---|---|
| `Read`/`Write`/`Seek` traits, generic bounds | WAL and SSTable writers are generic over `W: Write` so tests can inject failures | Why does passing a `W: Write` by value move it, and why does `&mut W` also implement `Write`? |
| Buffering and durability | `BufWriter` hides writes; `flush` is not `sync_all` | After `flush()` returns, what has and has not reached the disk? |
| Binary encoding, bit manipulation | Varints, CRC32, Bloom bit arrays | Why does `1u8 << n` panic in debug and what are the four explicit alternatives? |
| `Ord` and `BinaryHeap` | k-way merge needs a min-heap with a tie-break on source age | Why is `BinaryHeap` a max-heap, and which field order does `#[derive(Ord)]` use? |
| Iterator adaptors by hand | `MergeIter<I: Iterator<Item = io::Result<Entry>>>` | Why can the merge be generic over its inputs, and what does that buy over `Box<dyn Iterator>`? |
| `Drop` and RAII | `TempDir` for tests; closing files; cleanup on panic | In what order are locals and struct fields dropped, and why does `let _ = x;` drop immediately? |
| Error taxonomy | I/O failure vs data corruption vs caller mistakes vs a *torn tail* (not an error) | Which failures should the caller be able to match on, and which should be opaque? |
| Stable hashing | Bloom hashes are persisted in files | Why is `std::hash::Hash`/`DefaultHasher` the wrong tool for an on-disk format? |
| API design | `Db::open`, `Options` builder, `scan` iterator that borrows the db | Who owns the files, and what does `&self` vs `&mut self` promise to the caller? |

---

## Ground rules

1. **No `unwrap`/`expect`/panicking index on bytes read from disk.** A corrupt file must yield `Error::Corruption { .. }`, never a panic or an out-of-memory abort (never `Vec::with_capacity(n)` with `n` read from a file until you have bounded it).
2. **No `clone()` of keys or values on the read path** until you can state, in a comment, which borrow the compiler rejected. Memtable `get` returns `Option<&[u8]>`; SSTable `get` necessarily allocates — know which is which.
3. **Every function that does I/O is generic or takes a trait object where a test needs to inject failure**, not hard-wired to `File`.
4. **No crates.** Hash, CRC and varint are yours.
5. Every `File` you create is closed by ownership; no `mem::forget`, no leaking `Box::leak` tricks.
6. `cargo clippy --all-targets -- -D warnings` clean.

**Forbidden shortcuts (and why):**

- `std::hash::{Hash, Hasher, DefaultHasher}` for Bloom hashing: the std docs do not promise the algorithm is stable across releases, and your files outlive your compiler. Write FNV-1a (64-bit) and a second independent mix.
- `BTreeMap::range` as your SSTable index *in M3*: the point is to find a key in a file with a sparse in-memory index and a bounded linear scan of one block. (`BTreeMap` for the memtable is correct and expected.)
- `std::fs::read` on a whole SSTable to serve a `get`: it defeats the design and hides every `Seek` bug. Read the footer, the index, then one block.
- `File::set_len` tricks to "truncate the WAL on flush": rotate to a new file instead; you need to reason about which log contains which data.
- Copying a "varint" or CRC implementation from memory of another language without deriving the test vectors: you must be able to hand-encode 300 (`0xAC 0x02`) and the CRC32 of `"123456789"` (`0xCBF43926`) and match them.

---

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — before M1: moving a writer into a generic function

```rust
// check: E0382
use std::io::Write;
fn emit<W: Write>(mut w: W) -> std::io::Result<()> {
    w.write_all(b"hi")
}
fn main() {
    let mut buf: Vec<u8> = Vec::new();
    emit(buf).unwrap();
    emit(buf).unwrap();
}
```

**Predict:** error code and the note the compiler attaches about `Vec<u8>` not being `Copy`. **Run it.** Fix it **two different ways**: change the *call sites*, or change the *signature* of `emit` (what does `w: &mut W` do to what callers may pass?). **Explain:** `impl<W: Write + ?Sized> Write for &mut W` — find it in the std docs. Which of your fixes lets a caller keep using `buf` afterwards, and which lets `emit` accept `&mut File`, `Vec<u8>` and `Cursor<Vec<u8>>` alike?

### Lab 2 — before M2: what a `BufWriter` actually does

```rust
// check: ok
use std::io::{self, BufWriter, Write};
struct Spy { calls: usize, bytes: usize }
impl Write for Spy {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.calls += 1;
        self.bytes += b.len();
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
fn main() {
    let mut w = BufWriter::new(Spy { calls: 0, bytes: 0 });
    for _ in 0..3 {
        w.write_all(b"abcd").unwrap();
    }
    println!("{} {}", w.get_ref().calls, w.get_ref().bytes);
    w.flush().unwrap();
    println!("{} {}", w.get_ref().calls, w.get_ref().bytes);
}
```

**Predict** both lines before running. **Run it.** Then change the buffer with `BufWriter::with_capacity(8, …)` and predict again. **Explain:** `BufWriter` batches; `flush` pushes to the *inner writer*; for a `File` the inner writer is the OS page cache. Only `File::sync_all`/`sync_data` ask the kernel to put it on stable storage. Write down: after a power cut, which of {`write_all` returned, `flush` returned, `sync_data` returned} guarantee your WAL record exists? (Also read the `BufWriter` docs on what happens to errors when it is dropped.)

### Lab 3 — before M2: when does `Drop` run?

```rust
// check: ok
struct Guard(&'static str);
impl Drop for Guard {
    fn drop(&mut self) { println!("drop {}", self.0); }
}
struct Pair { first: Guard, second: Guard }
fn main() {
    let _a = Guard("a");
    let _b = Guard("b");
    let _ = Guard("c");
    let _p = Pair { first: Guard("p1"), second: Guard("p2") };
    println!("end of main");
}
```

**Predict** the full output order. **Run it.** **Explain:** locals drop in reverse declaration order, fields in declaration order, and `let _ = expr;` binds nothing so the temporary dies at the semicolon. Now imagine `let _ = TempDir::new()?;` at the top of a test. What does the test run against, and when does the directory vanish? Use `let _dir = …` and say why the leading underscore name differs from `_` alone.

### Lab 4 — before M5: a heap entry that is not `Ord`

```rust
// check: E0277
use std::collections::BinaryHeap;
struct Entry { key: Vec<u8>, src: usize }
fn main() {
    let mut heap = BinaryHeap::new();
    heap.push(Entry { key: b"k".to_vec(), src: 0 });
}
```

**Predict** the code and which trait the compiler names. **Run it.** Fix it **two ways**: `#[derive(PartialEq, Eq, PartialOrd, Ord)]`, and a hand-written `impl Ord`. **Explain, then experiment:** `BinaryHeap::pop` returns the *greatest* element. With the derive, in what order are `(key, src)` compared and who pops first when two sources have the same key? You need *smallest key first, then newest source first*. Express that using `std::cmp::Reverse` for one field and a manual `Ord` for the other, and write a 6-line test that pops four entries and asserts the order.

### Lab 5 — before M4: shifts, masks and a bit array

```rust
// check: ok
fn main() {
    let n = std::hint::black_box(9u32);
    println!("{:?} {}", 1u8.checked_shl(n), 1u8.wrapping_shl(n));
    let mut bits = vec![0u8; 2];
    let i = 13usize;
    bits[i / 8] |= 1 << (i % 8);
    println!("{:08b} {:08b}", bits[0], bits[1]);
    println!("{}", bits.iter().map(|b| b.count_ones()).sum::<u32>());
}
```

**Predict** three lines. **Run it.** Then replace `checked_shl(n)`/`wrapping_shl(n)` with `1u8 << n` and run in debug and in `--release`; write down both behaviours. **Explain:** shift amounts ≥ the bit width are an overflow: panic in debug, masked in release. Which of `checked_`, `wrapping_`, `overflowing_`, `saturating_` is correct for hashing, and which for *validating a length read from a file*?

---

## Requirements

**R1 — Public API.**
```rust
pub struct Db { /* private */ }
pub struct Options { /* builder */ }
impl Options {
    pub fn new() -> Options;                       // defaults: memtable 4 MiB, l0_trigger 4, bloom 10 bits/key, sync Always
    pub fn memtable_bytes(self, n: usize) -> Options;
    pub fn l0_trigger(self, n: usize) -> Options;
    pub fn bloom_bits_per_key(self, n: usize) -> Options;   // 0 disables the filter
    pub fn sync(self, p: SyncPolicy) -> Options;
}
pub enum SyncPolicy { Always, Never }
impl Db {
    pub fn open(dir: impl AsRef<Path>, opts: Options) -> Result<Db, Error>;
    pub fn put(&mut self, key: &[u8], value: &[u8]) -> Result<(), Error>;
    pub fn delete(&mut self, key: &[u8]) -> Result<(), Error>;
    pub fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, Error>;
    pub fn scan<'a>(&'a self, from: &[u8], to: Option<&[u8]>) -> Result<Scan<'a>, Error>;  // Iterator<Item = Result<(Vec<u8>, Vec<u8>), Error>>
    pub fn flush(&mut self) -> Result<(), Error>;      // force memtable to an SSTable
    pub fn compact(&mut self) -> Result<(), Error>;    // full compaction
    pub fn stats(&self) -> Stats;
}
```
Keys are non-empty and ≤ 64 KiB; values ≤ 16 MiB; violations are `Error::InvalidArgument`. Empty value is legal and distinct from a tombstone.

**R2 — Directory layout.** `dir/MANIFEST`, `dir/wal-<N>.log`, `dir/<N>.sst` (N zero-padded to 8 digits, strictly increasing, never reused; WAL and SSTable numbers may share one counter), `dir/*.tmp` for in-progress writes. A brand-new directory may have no MANIFEST yet: treat a missing MANIFEST as "no tables, oldest WAL = 1" (but a MANIFEST that exists and does not parse is `Corruption`).

**R3 — Varint.** Unsigned LEB128 (7 bits per byte, MSB = continuation). `encode(300) == [0xAC, 0x02]`. Decoding rejects overlong (a 10th byte with the continuation bit set, i.e. an 11th byte would be needed), overflow (10th byte > 1 with no continuation bit) and truncated input (slice ends mid-number) with distinct errors.

**R4 — WAL.** Record = `crc32:u32 LE` over the payload, `len: varint`, payload; payload = `op: u8` (`0` put, `1` delete), `klen: varint`, key, and for put `vlen: varint`, value. CRC is CRC-32/IEEE (reflected, poly `0xEDB88320`), implemented by you with a 256-entry table built in a `const fn`. On open, replay records in order; the first short or bad-CRC record ends replay and the file is truncated there (a *torn tail* is normal after a crash and must not be an error); a bad CRC followed by further valid-looking records is still treated as the tail, **but** `Stats::wal_bytes_discarded` records it.

**R5 — Memtable.** `BTreeMap<Vec<u8>, Slot>` where `Slot` is `Value(Vec<u8>)` or `Tombstone`, with a running byte-size estimate. Flush when the estimate reaches `memtable_bytes`.

**R6 — SSTable.** File layout: entries sorted by key, each `klen: varint, kind: u8 (0 put, 1 tombstone), [vlen: varint], key, [value]`; each run of 16 data entries (the last run may be shorter) is followed by `crc32: u32 LE` over the run's entry bytes (this is what makes the "any flipped byte in a run is `Corruption`" acceptance test possible; an index offset points at the first entry of a run, and a run ends where the next one starts, or at `index_off` for the last); then the sparse index (one entry per run, i.e. per 16 data entries: `klen: varint, key, offset: u64 LE`); then the Bloom block (zero bytes long when the filter is disabled, so `bloom_off + bloom_len == file_len - 32` gives its length); then a fixed 32-byte footer: `index_off u64, index_len u64, bloom_off u64, magic u64`, all LE. A `get` reads the footer, the index and Bloom (cached in memory after open), then at most one 16-entry run of the data section.

**R7 — Bloom filter.** `m = n_keys * bits_per_key` bits (rounded up to a multiple of 8, and at least 8 so that `% m` never divides by zero), `k = max(1, round(bits_per_key * 0.69))` probes via double hashing `h1 + i*h2`. Persisted as `k: u8`, `m: u64 LE`, bits. Make `h2` odd (or at least non-zero), otherwise every probe lands on the same bit. Measured false-positive rate with 10 bits/key on 100 000 present and 100 000 absent LCG-generated keys must be < 2% (a correct implementation measures about 0.8%; the textbook value for k = 7 is ~0.82%); use different prefixes or seeds for present and absent keys so that an "absent" key is never actually present; no false negatives, ever.

**R8 — Reads.** Order of consultation: memtable, then SSTables newest to oldest; the first hit (value or tombstone) wins. A Bloom "no" skips the file without any file I/O after open.

**R9 — Compaction.** When the SSTable count reaches `l0_trigger` after a flush, merge **all** tables into one with a k-way merge: for equal keys the newest source wins and the others are dropped; tombstones are dropped (this is a *full* compaction so nothing older can be hiding below). `compact()` forces it. Consequence: at rest there are never more than `l0_trigger - 1` tables. If every key was a tombstone the output is empty: write no table and commit a MANIFEST with an empty live set.

**R10 — MANIFEST and crash safety.** The MANIFEST lists live SSTable numbers and the number of the oldest WAL that is still needed. Any change to the live set is: write `MANIFEST.tmp`, `sync_all`, `rename` over `MANIFEST`, `sync_all` on the directory. On `open`, `.tmp` files and `.sst` files not in the MANIFEST are deleted, as are WALs numbered *below* the oldest-needed WAL. WALs numbered at or above it are **not** garbage even though the MANIFEST does not list them individually: a flush creates the new WAL before it commits the MANIFEST, and acknowledged writes may already be in it, so replay all of them in number order (a torn tail is only expected in the newest). A crash at *any* point of flush or compaction must leave the database equal to some prefix of the acknowledged operations (R12).

**R11 — Stats.** `Stats { bytes_written_user, bytes_written_disk, files_probed_by_get, bloom_negatives, sstables, wal_bytes_discarded }`. `bytes_written_user` = key + value bytes of accepted puts/deletes; `bytes_written_disk` = WAL records + SSTable files (MANIFEST optional, say which); `files_probed_by_get` counts each time a `get` reads a data run of a table (a Bloom "no" counts only in `bloom_negatives`); `bloom_negatives` counts filter rejections. Since `get` takes `&self`, those counters need `Cell`/atomics. Write amplification = `bytes_written_disk / bytes_written_user`.

**R12 — Crash-recovery tests.** (a) *Truncation sweep:* perform 200 operations, copy the WAL, truncate the copy at *every byte offset*, reopen: the visible state must equal the state after exactly *k* complete operations for some *k*, and *k* must be non-decreasing in the offset. These tests need access to internals (a failpoint between "new table renamed" and "old tables deleted" cannot be injected through the public API), so write (b) and (c) as unit tests inside `src/` under `#[cfg(test)]`, or expose a `#[doc(hidden)]` hook; files in `tests/*.rs` cannot see `#[cfg(test)]` items, so `TempDir`, `Lcg` and `FailAfter` must be duplicated there or live in a normal (doc-hidden) module. Use `SyncPolicy::Never` in sweeps: on macOS `sync_data` costs a few ms (it issues `F_FULLFSYNC`), so thousands of synced puts make a test or benchmark take minutes. For (a), give values about 24+ bytes so that 200 operations exceed 5 KiB; deleting an absent key still writes a record, so two different *k* can show the same state: pick the smallest non-decreasing match. (b) *Failpoint writer:* `FailAfter<W>(budget)` returns `Err` once `budget` bytes have been written; sweep the budget over a flush and a compaction; reopen must succeed with a consistent state. (c) *Resurrection test:* put `k`, flush, delete `k`, flush, compact with a failpoint between "new table renamed" and "old tables deleted"; after reopen `get(k)` is `None`.

**Example session (binary `lsm-cli`)**
```text
$ lsm-cli /tmp/db put user:1 alice
$ lsm-cli /tmp/db get user:1
alice
$ lsm-cli /tmp/db del user:1 && lsm-cli /tmp/db get user:1
(nil)
$ lsm-cli /tmp/db bench --n 200000 --value-size 100
write amp 3.1  read amp 1.04 files/get  bloom negatives 96.2%   (illustrative; your numbers will differ, e.g. ~2.7-3.8 write amp depending on `l0_trigger`)
```
Run `bench` with `SyncPolicy::Never` (or a `--sync` flag): with `Always`, 200 000 puts at a few ms per sync takes many minutes on macOS.

---

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | Varint + CRC32 + `TempDir` test helper | R3 vectors pass; `TempDir` removes itself on success and *keeps* itself when the test panics |
| M2 | WAL writer/reader, generic over `Write`/`Read` | R4 incl. truncation sweep on a bare WAL |
| M3 | SSTable writer + reader (no Bloom) | round-trip 10 000 sorted entries; `get` reads ≤ 1 data run; corrupt footer → `Corruption` |
| M4 | Bloom filter | R7 measured, filter persisted and reloaded |
| M5 | Merge iterator + compaction | merged output sorted and deduped; newest wins; tombstones dropped only in full compaction |
| M6 | `Db` assembling it all + MANIFEST | R12 (a), (b), (c) green |
| M7 | API polish, `scan`, `Options`, docs | doc-tests on all public items; `Db: Send` asserted; `scan` borrows the db (compile-fail test in docs) |
| M8 | Benchmarks and amplification report | R11 table in `DESIGN.md` for 3 settings of `l0_trigger` and Bloom on/off |

*Rough effort per milestone:* M1 3h, M2 4h, M3 5h, M4 3h, M5 4h, M6 7h, M7 3h, M8 3h (about 32 h).

**Think first / Checkpoint:**

- **M1.** *Think first:* What is the type of a varint decoder's input — `&[u8]`, `impl Read`, or `&mut &[u8]`? What does each choice make easy and awkward (hint: `impl Read for &[u8]` advances the slice)? *Checkpoint:* what are the three ways decoding can fail and how does each appear in your error type?
- **M2.** *Think first:* Which layer owns the `BufWriter` and who calls `flush`/`sync_all`? Draw the sequence for one `put` with `SyncPolicy::Always`. *Checkpoint:* the crash happens after `write_all` but before `sync_data`; what can the reader see on restart and which of your code paths handles each possibility?
- **M3.** *Think first:* The reader needs `Read + Seek`. Do you store a `File`, a generic `R: Read + Seek`, or open per call? How does `get(&self)` seek if seeking needs `&mut`? List three designs (e.g. `&File` implements `Read`/`Seek`; `std::os::unix::fs::FileExt::read_at`; a `RefCell<R>`) and the cost of each. *Checkpoint:* what breaks if two threads share your reader?
- **M4.** *Think first:* Where are the two base hashes computed — at write time over the key bytes only? What if someone changes the hash later? (File-format versioning: where does the version live?) *Checkpoint:* derive the false-positive rate for `bits_per_key = 10, k = 7` and compare with your measurement.
- **M5.** *Think first:* What is the type of a merge input — `Box<dyn Iterator<…>>` or a generic parameter? How does the heap break ties so the newest source wins, and how does the iterator "peek" the next entry of the source it just popped from? *Checkpoint:* why must the merge dedupe *after* the heap pops, not before?
- **M6.** *Think first:* List every file operation of a flush in order, and for each prefix of that list say what state a crash leaves and why recovery handles it. Do the same for compaction. *Checkpoint:* where exactly is the commit point of a flush? Of a compaction?
- **M7.** *Think first:* What does `scan(&self)` borrow, and what does that forbid the caller from doing while iterating? What did you decide about `&self` for `get` given M3's seek problem? *Checkpoint:* show the compile error a caller gets if they call `put` during a `scan`, and explain it in one sentence.
- **M8.** *Think first:* What is the *hypothesis* you are testing (e.g. "Bloom filters cut files probed per negative get by ≥ 90%")? *Checkpoint:* which of your numbers surprised you, and what experiment would explain it?

---

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs          Db, Options, Error, Stats re-exports
src/varint.rs       fn encode(v: u64, out: &mut Vec<u8>);  fn decode(r: &mut impl Read) -> Result<u64, VarintError>
src/crc.rs          const TABLE: [u32; 256];  fn crc32(bytes: &[u8]) -> u32
src/wal.rs          struct WalWriter<W: Write>;  struct WalReader<R: Read>;  enum Op<'a>
src/memtable.rs     struct MemTable;  enum Slot
src/bloom.rs        struct Bloom;  fn might_contain(&self, key: &[u8]) -> bool
src/sstable.rs      struct TableWriter<W: Write>;  struct Table;  struct TableIter
src/merge.rs        struct MergeIter<I>;
src/manifest.rs     fn load(dir: &Path) -> Result<Manifest>;  fn commit(dir: &Path, m: &Manifest) -> Result<()>
src/testutil.rs     TempDir, FailAfter<W>, Lcg   (#[cfg(test)] or a dev-only module)
```
```rust
pub struct MergeIter<I: Iterator<Item = std::io::Result<Entry>>> { /* heap of (Reverse(key), Reverse(src)) + the sources */ }
impl<I: Iterator<Item = std::io::Result<Entry>>> Iterator for MergeIter<I> { type Item = std::io::Result<Entry>; fn next(&mut self) -> Option<Self::Item>; }
pub struct Lcg(u64);
impl Lcg { pub fn next_u64(&mut self) -> u64; }
```

### Decisions you must make and justify in `DESIGN.md`

- **Error type:** one flat enum, or `Error { kind: ErrorKind, source: Option<Box<dyn Error + Send + Sync>> }`? A public enum is matchable but every new variant is a breaking change unless `#[non_exhaustive]`. What can callers actually *do* differently for each variant? (Retry? Repair? Report?)
- **Entry representation:** `Entry { key: Vec<u8>, slot: Slot }` allocates per entry; `Entry<'a>` borrowing from a block buffer avoids it but pins the buffer — what does that do to `Iterator::next` (a *lending* iterator cannot be expressed with `Iterator`)? Choose and measure.
- **Where do checksums live for SSTables?** Per entry (cheap to verify, space cost) or per data run? Whatever you pick, what does `get` verify?
- **Concurrency:** v1 is single-threaded (`&mut self` writes). Is `Db: Sync` still useful? What would a background compaction thread have to own, and what does `Arc<Vec<Table>>` snapshotting buy (module 09 preview)?
- **Tombstone retention:** you drop them only on full compaction. What would change with levels?

### Compiler errors you WILL hit

- **E0382 use of moved value** passing `BufWriter<File>` into helper after helper (Lab 1). Shape: helpers take `&mut impl Write`.
- **E0502 cannot borrow `self.memtable` as immutable because `self.wal` is borrowed mutably** — only when you wrote a method taking `&mut self` that you call with a field borrowed. Shape: split the struct into independently borrowable fields and call free functions with those fields, not `self` methods.
- **E0277 `?` couldn't convert the error** returning `Result<_, Error>` from `io::Result` functions without `impl From<io::Error> for Error`. Shape: add the `From`; but ask whether you *lose context* (which file? which offset?) and decide where to add it with `map_err`.
- **E0507 cannot move out of a `BTreeMap` slot / borrowed content** when flushing: `for (k, slot) in &self.map` yields references. Shape: iterate by reference and write bytes (no ownership needed), or `std::mem::take(&mut self.map)` once to swap in a fresh memtable and consume the old one.
- **E0515 returns a reference to data owned by the current function** from a `get` that decodes into a local buffer. Shape: return an owned `Vec<u8>`; know *why* the memtable can return a slice and the SSTable cannot.

### Hints

<details><summary>Hint 1 (nudge): crash tests first</summary>
Write the truncation-sweep test against a *stub* WAL before the real one is complete. It will fail for the right reasons and tell you exactly what the reader must do with a record that stops mid-varint.
</details>

<details><summary>Hint 2 (concept): reading from a slice</summary>
`&[u8]` implements `Read` by *shrinking itself*: `let mut cur: &[u8] = &buf; cur.read_exact(&mut x)?;` leaves `cur` pointing at the rest. A decoder taking `&mut &[u8]` or `impl Read` composes with files and in-memory buffers using the same code. Beware `read_exact` returning `UnexpectedEof`: decide how that maps to "torn tail" vs "corruption" (it depends on *where* in the file it happens).
</details>

<details><summary>Hint 3 (concept): sparse index lookup</summary>
Keep the index as `Vec<(Vec<u8>, u64)>` sorted by key. The candidate run starts at the last index entry whose key is ≤ the target — a job for `slice::partition_point`. Then scan forward at most 16 entries, stopping early when you see a key greater than the target (the file is sorted; use that fact).
</details>

<details><summary>Hint 4 (concept): newest wins in the heap</summary>
Make the heap entry `(Reverse(key), Reverse(age_rank))` where lower rank = newer source. After `pop`, keep popping while the top has the same key, and discard those (they are older versions). Refill the heap from *each source you popped from*. Where do you store "the iterator for source i" so that refill needs no `clone`?
</details>

<details><summary>Hint 5 (shape): compaction commit order</summary>
(1) write `N.sst.tmp` through a `BufWriter`, `flush`, `sync_all`; (2) rename to `N.sst`; (3) write the new MANIFEST (live = {N}); (4) delete old `.sst` files. A crash before (3) leaves N unreferenced garbage; after (3) the old files are garbage. The *only* commit point is the MANIFEST rename. Walk Test R12(c) through this list.
</details>

---

## Acceptance criteria

- `cargo test` green including R12 (a)–(c); the truncation sweep covers every offset of a ≥ 5 KiB WAL.
- Varint vectors: `0→[0]`, `127→[0x7F]`, `128→[0x80,0x01]`, `300→[0xAC,0x02]`, `u64::MAX` is 10 bytes and round-trips; CRC32 of `"123456789"` is `0xCBF43926`.
- Property-style tests (LCG, fixed seeds): a random op sequence applied to `Db` and to a `BTreeMap<Vec<u8>, Vec<u8>>` model agree on every `get` and on full `scan`, across reopen and compaction at random points.
- Corruption tests: flipping any single byte of a data run is detected on `get` of a key in that run (or on scan) as `Corruption`, never a panic; a truncated SSTable is `Corruption`.
- Bloom FPR < 2% (R7); with the filter on, `files_probed_by_get` for absent keys averages < 0.1 after 100 000 puts across ≥ 4 tables (use `l0_trigger(8)`: with the default 4, R9 leaves at most 3 tables at rest; a correct build measures about 0.03-0.05 probes per absent get).
- `cargo clippy --all-targets -- -D warnings` clean. If you use `unsafe` (you should not need to), each block has `// SAFETY:`.
- `TempDir` test helper: unique names without `rand` (process id + atomic counter + a nanosecond timestamp); leaves no directories in `/tmp` after a green run.
- `DESIGN.md` contains the amplification table with the command lines used.

---

## Reflection (write in DESIGN.md)

1. After `BufWriter::flush()` returns `Ok`, what do you know about the data? After `File::sync_all()`? Why do we also sync the *directory* after a rename?
2. `impl Write for &mut W` exists. What problem would generic code have without it?
3. Why is a *torn WAL tail* not an error, while a bad CRC in the middle of an SSTable is? Where did you encode the difference in your types?
4. **What would break if** the merge heap used `(key, age)` ordered by `age` ascending with a plain max-heap? Produce the failing 3-entry example.
5. Why can `Memtable::get` return `Option<&[u8]>` but `Db::get` returns `Option<Vec<u8>>`? Which lifetime would the slice version need and who would have to keep what alive?
6. **How would this look in your first language and why is the Rust version different?** Think about closing files, error handling on close, and who prevents using a table after compaction deleted it.
7. Why must the Bloom hashes be hand-written even though `DefaultHasher` exists? What does that say about the difference between *in-process* and *persisted* invariants?
8. `Scan<'a>` borrows `&'a Db`. Which bug classes does that rule out compared with a C++ iterator over a `std::map` you mutate while iterating?

---

## Stretch goals

1. **Leveled compaction** (L0 overlapping, L1+ non-overlapping with key ranges per file) and a read path that consults at most one file per level; measure write amplification vs the full-compaction design.
2. **Prefix encoding** (no general-purpose compression) of keys within a run (shared-prefix length varints); measure the size win on `user:000123`-style keys.
3. **Background compaction thread** using `Arc` snapshots of the table list and a channel (module 09): what must the thread own, and how do deletions of old files avoid racing readers?
4. **`mmap`-free zero-copy reads** with a block cache `HashMap<(file, offset), Rc<[u8]>>` → `Arc<[u8]>` (module 08 → 09), and an LRU policy you reuse from your module 08 project.
5. **Snapshot iterators:** `db.snapshot()` returning a handle that pins a table set; scan sees a frozen view while writes proceed.
6. **Group commit:** batch concurrent `put`s into one `sync_data` (module 09) and measure latency vs throughput.

---

## Further reading

- The Rust standard library docs: `std::io` module overview, `BufWriter`, `File::sync_all`, `std::os::unix::fs::FileExt`, `std::collections::BinaryHeap`, `std::cmp::Reverse`.
- Rust Book ch. 9 (errors), ch. 15.3 (`Drop`), ch. 13.2 (iterators).
- Rust API Guidelines (rust-lang.github.io/api-guidelines), esp. the "Future proofing" and "Dependability" chapters.
- The LevelDB documentation files `doc/impl.md` and `doc/table_format.md` (github.com/google/leveldb), for the design this project simplifies.
- Martin Kleppmann, *Designing Data-Intensive Applications*, ch. 3 (LSM-trees, SSTables, Bloom filters).
- Bloom, "Space/time trade-offs in hash coding with allowable errors" (1970), for the false-positive formula.
