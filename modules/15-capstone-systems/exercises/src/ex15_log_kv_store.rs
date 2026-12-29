//! # ex15 — Log-structured KV store: append-only log + in-memory index + compaction
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** the core of capstone 1 (a Bitcask-style store), using the record format of ex14.
//!
//! ```text
//!   data.log (append-only)                          index: HashMap<key, ValuePos>
//!   ┌──────────────┬──────────────┬─────────────┐   "a" -> { offset: 58, len: 1 }
//!   │ PUT a=1      │ PUT b=hello  │ PUT a=2     │   "b" -> { offset: 30, len: 5 }
//!   └──────────────┴──────────────┴─────────────┘
//!     dead bytes ↑ (superseded)                     get(a): seek(58), read 1 byte
//! ```
//!
//! - **Writes** append a record (sequential I/O: the fastest thing a disk does) and update the
//!   index. Nothing is ever modified in place.
//! - **Reads** are one hash lookup plus one positioned read.
//! - **Startup** replays the log to rebuild the index. A torn or corrupt **tail** (crash during
//!   the last write) is truncated away; everything before it is kept.
//! - **Compaction** rewrites only live records to `data.log.compact`, fsyncs it, then
//!   atomically `rename`s it over `data.log`. A crash at any point leaves either the old or
//!   the new complete file.
//!
//! API: `open(dir)`, `set`, `get`, `remove`, `len`, `compact`, `dead_bytes`, `file_len`, `sync`.
//! `dead_bytes` = bytes in the log that no longer contribute to the current state (overwritten
//! puts, removed puts, and the tombstones themselves): the signal for when to compact.
//!
//! **Concepts:** `OpenOptions` (read + append), `Seek` + `read_exact`, `File::set_len` to
//! truncate, `sync_all` vs `flush` (a `File` has no user-space buffer: `flush` is a no-op;
//! `sync_all` is the actual durability barrier), atomic rename, `io::Result` everywhere, tests
//! that use `std::env::temp_dir()` with a cleanup guard.
//!
//! **Hints (progressive):**
//! 1. `open`: `create_dir_all`, open `data.log` with `.read(true).append(true).create(true)`,
//!    `read_to_end` it, then loop `decode` from offset 0. Stop at `Ok(None)` or `Err(_)`; if
//!    the stop offset is before EOF, `set_len(offset)`.
//! 2. Index entry: value offset = record offset + `HEADER_LEN` + key length.
//! 3. When applying a record during replay, the *previous* entry for that key (if any) becomes
//!    dead: add its full record size to `dead_bytes`. A tombstone is itself dead.
//! 4. Because the file is in append mode, every write goes to the end regardless of the seek
//!    position used by `get`. Track the end offset yourself (`write_offset`).
//!
//! **Run:** `cargo test -p m15-exercises ex15`

use crate::ex14_log_record::{HEADER_LEN, Record, decode, encode};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const DATA_FILE: &str = "data.log";
const COMPACT_FILE: &str = "data.log.compact";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ValuePos {
    /// Offset of the first **value** byte in the log.
    value_offset: u64,
    value_len: u32,
    /// Size of the whole record, so we know how many bytes die when it is superseded.
    record_len: u64,
}

#[derive(Debug)]
pub struct LogStore {
    dir: PathBuf,
    file: File,
    index: HashMap<Vec<u8>, ValuePos>,
    write_offset: u64,
    dead_bytes: u64,
}

fn open_log(path: &Path) -> io::Result<File> {
    todo!()
}

impl LogStore {
    /// Opens (or creates) a store in `dir`, replaying the log to rebuild the index.
    pub fn open(dir: impl AsRef<Path>) -> io::Result<Self> {
        todo!()
    }

    /// Updates the index and dead-byte accounting for a record located at `offset`.
    fn apply(&mut self, rec: &Record, offset: u64, record_len: u64) {
        todo!()
    }

    fn append(&mut self, rec: &Record) -> io::Result<()> {
        todo!()
    }

    pub fn set(&mut self, key: &[u8], value: &[u8]) -> io::Result<()> {
        todo!()
    }

    pub fn get(&mut self, key: &[u8]) -> io::Result<Option<Vec<u8>>> {
        todo!()
    }

    /// Removes `key`. Returns whether it existed. Writes a tombstone only if it did.
    pub fn remove(&mut self, key: &[u8]) -> io::Result<bool> {
        todo!()
    }

    pub fn contains(&self, key: &[u8]) -> bool {
        todo!()
    }

    pub fn len(&self) -> usize {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    pub fn dead_bytes(&self) -> u64 {
        todo!()
    }

    pub fn file_len(&self) -> u64 {
        todo!()
    }

    /// Durability barrier: returns once data is on stable storage.
    pub fn sync(&mut self) -> io::Result<()> {
        todo!()
    }

    /// Rewrites the log with only live records, then atomically swaps it in.
    pub fn compact(&mut self) -> io::Result<()> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A unique temp directory removed on drop, even if the test panics.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static N: AtomicUsize = AtomicUsize::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            let p =
                std::env::temp_dir().join(format!("m15-ex15-{}-{name}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            TempDir(p)
        }
        fn log(&self) -> PathBuf {
            self.0.join(DATA_FILE)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn set_get_overwrite_remove() {
        let d = TempDir::new("basic");
        let mut s = LogStore::open(&d.0).unwrap();
        assert!(s.is_empty());
        assert_eq!(s.get(b"a").unwrap(), None);
        s.set(b"a", b"1").unwrap();
        s.set(b"b", b"hello").unwrap();
        assert_eq!(s.get(b"a").unwrap(), Some(b"1".to_vec()));
        s.set(b"a", b"2").unwrap();
        assert_eq!(s.get(b"a").unwrap(), Some(b"2".to_vec()));
        assert_eq!(s.len(), 2);
        assert!(s.remove(b"a").unwrap());
        assert!(!s.remove(b"a").unwrap());
        assert!(!s.contains(b"a"));
        assert_eq!(s.get(b"a").unwrap(), None);
        assert_eq!(s.get(b"b").unwrap(), Some(b"hello".to_vec()));
    }

    #[test]
    fn file_len_matches_disk() {
        let d = TempDir::new("len");
        let mut s = LogStore::open(&d.0).unwrap();
        s.set(b"key", b"value").unwrap(); // 12 + 3 + 5
        s.remove(b"key").unwrap(); // 12 + 3
        assert_eq!(s.file_len(), 35);
        s.sync().unwrap();
        assert_eq!(fs::metadata(d.log()).unwrap().len(), 35);
    }

    #[test]
    fn removing_a_missing_key_writes_nothing() {
        let d = TempDir::new("noop-remove");
        let mut s = LogStore::open(&d.0).unwrap();
        assert!(!s.remove(b"ghost").unwrap());
        assert_eq!(s.file_len(), 0);
    }

    #[test]
    fn persists_across_reopen() {
        let d = TempDir::new("reopen");
        {
            let mut s = LogStore::open(&d.0).unwrap();
            s.set(b"x", b"1").unwrap();
            s.set(b"y", b"2").unwrap();
            s.set(b"x", b"3").unwrap();
            s.remove(b"y").unwrap();
            s.sync().unwrap();
        }
        let mut s = LogStore::open(&d.0).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s.get(b"x").unwrap(), Some(b"3".to_vec()));
        assert_eq!(s.get(b"y").unwrap(), None);
        // Appending after reopen must land at the end, not overwrite.
        s.set(b"z", b"9").unwrap();
        drop(s);
        let mut s = LogStore::open(&d.0).unwrap();
        assert_eq!(s.get(b"x").unwrap(), Some(b"3".to_vec()));
        assert_eq!(s.get(b"z").unwrap(), Some(b"9".to_vec()));
    }

    #[test]
    fn dead_bytes_accounting() {
        let d = TempDir::new("dead");
        let mut s = LogStore::open(&d.0).unwrap();
        s.set(b"k", b"aaaa").unwrap(); // 17 bytes
        assert_eq!(s.dead_bytes(), 0);
        s.set(b"k", b"bb").unwrap(); // first record dies: 17
        assert_eq!(s.dead_bytes(), 17);
        s.remove(b"k").unwrap(); // second (15) + tombstone (13)
        assert_eq!(s.dead_bytes(), 17 + 15 + 13);
        assert_eq!(s.dead_bytes(), s.file_len());
        drop(s);
        let s = LogStore::open(&d.0).unwrap();
        assert_eq!(
            s.dead_bytes(),
            45,
            "replay must reproduce the same accounting"
        );
    }

    #[test]
    fn torn_tail_is_truncated() {
        let d = TempDir::new("torn");
        {
            let mut s = LogStore::open(&d.0).unwrap();
            s.set(b"good", b"value").unwrap();
        }
        let good_len = fs::metadata(d.log()).unwrap().len();
        // Simulate a crash mid-write: append the first 7 bytes of another record.
        let mut partial = Vec::new();
        encode(
            &Record::Put {
                key: b"bad".to_vec(),
                value: b"zzz".to_vec(),
            },
            &mut partial,
        );
        OpenOptions::new()
            .append(true)
            .open(d.log())
            .unwrap()
            .write_all(&partial[..7])
            .unwrap();

        let mut s = LogStore::open(&d.0).unwrap();
        assert_eq!(s.get(b"good").unwrap(), Some(b"value".to_vec()));
        assert_eq!(s.get(b"bad").unwrap(), None);
        assert_eq!(
            fs::metadata(d.log()).unwrap().len(),
            good_len,
            "torn bytes removed"
        );
        s.set(b"after", b"crash").unwrap();
        drop(s);
        let mut s = LogStore::open(&d.0).unwrap();
        assert_eq!(s.get(b"after").unwrap(), Some(b"crash".to_vec()));
        assert_eq!(s.len(), 2);
    }

    #[test]
    fn corrupt_tail_record_is_dropped() {
        let d = TempDir::new("corrupt");
        {
            let mut s = LogStore::open(&d.0).unwrap();
            s.set(b"a", b"1").unwrap();
            s.set(b"b", b"2").unwrap();
        }
        let mut bytes = fs::read(d.log()).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xFF; // flip the value byte of "b"
        fs::write(d.log(), &bytes).unwrap();
        let mut s = LogStore::open(&d.0).unwrap();
        assert_eq!(s.get(b"a").unwrap(), Some(b"1".to_vec()));
        assert_eq!(s.get(b"b").unwrap(), None);
        assert_eq!(s.file_len(), 14);
    }

    #[test]
    fn compaction_shrinks_and_preserves() {
        let d = TempDir::new("compact");
        let mut s = LogStore::open(&d.0).unwrap();
        for round in 0..50 {
            for k in 0..10 {
                s.set(format!("key{k}").as_bytes(), format!("v{round}").as_bytes())
                    .unwrap();
            }
        }
        s.remove(b"key3").unwrap();
        let before = s.file_len();
        assert!(s.dead_bytes() > 0);
        s.compact().unwrap();
        assert_eq!(s.dead_bytes(), 0);
        assert!(s.file_len() < before / 10, "{} vs {before}", s.file_len());
        assert_eq!(s.len(), 9);
        assert_eq!(s.get(b"key7").unwrap(), Some(b"v49".to_vec()));
        assert_eq!(s.get(b"key3").unwrap(), None);
        assert!(!d.0.join(COMPACT_FILE).exists());
        // Writes after compaction, then reopen.
        s.set(b"new", b"x").unwrap();
        drop(s);
        let mut s = LogStore::open(&d.0).unwrap();
        assert_eq!(s.len(), 10);
        assert_eq!(s.get(b"key0").unwrap(), Some(b"v49".to_vec()));
        assert_eq!(s.get(b"new").unwrap(), Some(b"x".to_vec()));
        assert_eq!(s.dead_bytes(), 0);
    }

    #[test]
    fn leftover_compaction_file_is_ignored() {
        let d = TempDir::new("leftover");
        {
            let mut s = LogStore::open(&d.0).unwrap();
            s.set(b"k", b"v").unwrap();
        }
        fs::write(d.0.join(COMPACT_FILE), b"half-written garbage").unwrap();
        let mut s = LogStore::open(&d.0).unwrap();
        assert_eq!(s.get(b"k").unwrap(), Some(b"v".to_vec()));
        assert!(!d.0.join(COMPACT_FILE).exists());
    }

    #[test]
    fn binary_and_empty_values() {
        let d = TempDir::new("binary");
        let mut s = LogStore::open(&d.0).unwrap();
        s.set(&[0, 159, 146, 150], &[255, 0, 13, 10]).unwrap();
        s.set(b"empty", b"").unwrap();
        s.set(b"", b"empty key").unwrap();
        drop(s);
        let mut s = LogStore::open(&d.0).unwrap();
        assert_eq!(
            s.get(&[0, 159, 146, 150]).unwrap(),
            Some(vec![255, 0, 13, 10])
        );
        assert_eq!(s.get(b"empty").unwrap(), Some(vec![]));
        assert_eq!(s.get(b"").unwrap(), Some(b"empty key".to_vec()));
    }

    #[test]
    fn many_keys_roundtrip() {
        let d = TempDir::new("many");
        let mut s = LogStore::open(&d.0).unwrap();
        for i in 0..1_000u32 {
            s.set(&i.to_le_bytes(), &(i * 7).to_be_bytes()).unwrap();
        }
        drop(s);
        let mut s = LogStore::open(&d.0).unwrap();
        assert_eq!(s.len(), 1_000);
        for i in (0..1_000u32).step_by(37) {
            assert_eq!(
                s.get(&i.to_le_bytes()).unwrap(),
                Some((i * 7).to_be_bytes().to_vec())
            );
        }
    }
}
