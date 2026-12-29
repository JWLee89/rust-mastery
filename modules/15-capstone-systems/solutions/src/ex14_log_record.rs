//! # ex14 — On-disk record format with CRC32 (capstone 1, stage 1)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** define the binary record format of a log-structured key-value store and
//! implement `encode`/`decode` plus a table-driven CRC-32 (computed at **compile time** with a
//! `const fn`). The store in ex15 appends these records to a file.
//!
//! ```text
//!   offset: 0        4          8          12         12+klen
//!           ┌────────┬──────────┬──────────┬──────────┬────────────┐
//!           │ crc32  │ key_len  │ val_len  │ key ...  │ value ...  │
//!           │ u32 LE │ u32 LE   │ u32 LE   │          │            │
//!           └────────┴──────────┴──────────┴──────────┴────────────┘
//!           crc covers bytes [4..end]. val_len == u32::MAX marks a TOMBSTONE (delete),
//!           which has no value bytes.
//! ```
//!
//! Why a checksum? A crash can leave a **torn write** (only part of the last record on disk),
//! and disks/filesystems occasionally return corrupted bytes. On recovery we must detect both
//! and stop at the last good record instead of loading garbage.
//!
//! `decode` distinguishes three outcomes, like the RESP parser in ex07:
//! `Ok(Some((record, len)))`, `Ok(None)` (buffer ends mid-record: a torn tail), and
//! `Err(Corrupt)` (complete bytes, wrong checksum) / `Err(TooLarge)`.
//!
//! **Concepts:** explicit little-endian encoding (`to_le_bytes` / `from_le_bytes`), never
//! relying on in-memory struct layout for persistence, `const fn` lookup tables, `try_into`
//! from slices to arrays, size limits as a defence against corrupted length fields.
//!
//! **Hints (progressive):**
//! 1. CRC-32 (IEEE, reflected): polynomial `0xEDB8_8320`, init `0xFFFF_FFFF`, final XOR
//!    `0xFFFF_FFFF`. Table entry `i`: start with `c = i`, 8 times: `c = if c & 1 != 0
//!    { POLY ^ (c >> 1) } else { c >> 1 }`. `const fn` can use `while` loops (not `for`).
//! 2. Per byte: `crc = TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8)`.
//! 3. `u32::from_le_bytes(buf[4..8].try_into().unwrap())` reads a field.
//!
//! **Run:** `cargo test -p m15-exercises ex14`

use std::fmt;

pub const HEADER_LEN: usize = 12;
pub const TOMBSTONE: u32 = u32::MAX;
/// Keys or values larger than this are rejected (and a corrupted length field that claims
/// 4 GiB is reported as `TooLarge` instead of making us wait for 4 GiB of input).
pub const MAX_FIELD_LEN: u32 = 64 * 1024 * 1024;

const POLY: u32 = 0xEDB8_8320;

const fn make_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { POLY ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

/// Computed by the compiler; lives in the binary's read-only data. Zero runtime init cost.
static CRC_TABLE: [u32; 256] = make_table();

/// CRC-32/ISO-HDLC (the one used by zip, gzip, PNG, Ethernet).
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = CRC_TABLE[((crc ^ u32::from(b)) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    Put { key: Vec<u8>, value: Vec<u8> },
    Delete { key: Vec<u8> },
}

impl Record {
    pub fn key(&self) -> &[u8] {
        match self {
            Record::Put { key, .. } | Record::Delete { key } => key,
        }
    }

    /// Size of the encoded record in bytes.
    pub fn encoded_len(&self) -> usize {
        HEADER_LEN
            + match self {
                Record::Put { key, value } => key.len() + value.len(),
                Record::Delete { key } => key.len(),
            }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    /// All bytes present but the checksum does not match.
    Corrupt,
    /// A length field exceeds `MAX_FIELD_LEN` (or is the tombstone marker in the key field).
    TooLarge,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Corrupt => f.write_str("record checksum mismatch"),
            DecodeError::TooLarge => f.write_str("record length field out of range"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// Appends the encoding of `rec` to `out`. Panics if a field exceeds `MAX_FIELD_LEN`
/// (callers validate user input before it gets here).
pub fn encode(rec: &Record, out: &mut Vec<u8>) {
    let start = out.len();
    out.extend_from_slice(&[0; 4]); // crc placeholder, filled in below
    let (key, value) = match rec {
        Record::Put { key, value } => (key, Some(value)),
        Record::Delete { key } => (key, None),
    };
    let klen = u32::try_from(key.len())
        .ok()
        .filter(|&n| n <= MAX_FIELD_LEN)
        .expect("key too large");
    out.extend_from_slice(&klen.to_le_bytes());
    match value {
        Some(v) => {
            let vlen = u32::try_from(v.len())
                .ok()
                .filter(|&n| n <= MAX_FIELD_LEN)
                .expect("value too large");
            out.extend_from_slice(&vlen.to_le_bytes());
            out.extend_from_slice(key);
            out.extend_from_slice(v);
        }
        None => {
            out.extend_from_slice(&TOMBSTONE.to_le_bytes());
            out.extend_from_slice(key);
        }
    }
    let crc = crc32(&out[start + 4..]);
    out[start..start + 4].copy_from_slice(&crc.to_le_bytes());
}

fn read_u32(buf: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(buf[at..at + 4].try_into().expect("4-byte slice"))
}

/// Decodes one record from the start of `buf`.
pub fn decode(buf: &[u8]) -> Result<Option<(Record, usize)>, DecodeError> {
    if buf.len() < HEADER_LEN {
        return Ok(None);
    }
    let crc = read_u32(buf, 0);
    let klen = read_u32(buf, 4);
    let vlen = read_u32(buf, 8);
    if klen > MAX_FIELD_LEN || (vlen != TOMBSTONE && vlen > MAX_FIELD_LEN) {
        return Err(DecodeError::TooLarge);
    }
    let klen = klen as usize;
    let body_len = klen + if vlen == TOMBSTONE { 0 } else { vlen as usize };
    let total = HEADER_LEN + body_len;
    if buf.len() < total {
        return Ok(None);
    }
    if crc32(&buf[4..total]) != crc {
        return Err(DecodeError::Corrupt);
    }
    let key = buf[HEADER_LEN..HEADER_LEN + klen].to_vec();
    let rec = if vlen == TOMBSTONE {
        Record::Delete { key }
    } else {
        Record::Put {
            key,
            value: buf[HEADER_LEN + klen..total].to_vec(),
        }
    };
    Ok(Some((rec, total)))
}

// Alternative approaches:
// - Bitcask also stores a timestamp per record (for merge ordering across files) and keeps a
//   "hint file" (key → offset) next to each sealed data file so startup need not read values.
// - Varint lengths (LEB128) save space for small keys; fixed-width fields allow O(1) header
//   parsing and random access. CRC32C (Castagnoli) has hardware support on x86/ARM.

#[cfg(test)]
mod tests {
    use super::*;

    fn put(k: &str, v: &str) -> Record {
        Record::Put {
            key: k.into(),
            value: v.into(),
        }
    }

    fn enc(r: &Record) -> Vec<u8> {
        let mut v = Vec::new();
        encode(r, &mut v);
        v
    }

    #[test]
    fn crc32_known_vectors() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
    }

    #[test]
    fn table_entries() {
        // Called at runtime here so the exercise crate compiles while `make_table` is still
        // `todo!()` (a `const` item would be evaluated at compile time and fail the build).
        let t = make_table();
        assert_eq!(t[0], 0);
        assert_eq!(t[1], 0x7707_3096);
        assert_eq!(t[255], 0x2D02_EF8D);
    }

    #[test]
    fn exact_layout() {
        let bytes = enc(&put("ab", "xyz"));
        assert_eq!(bytes.len(), 12 + 2 + 3);
        assert_eq!(&bytes[4..8], &2u32.to_le_bytes());
        assert_eq!(&bytes[8..12], &3u32.to_le_bytes());
        assert_eq!(&bytes[12..], b"abxyz");
        assert_eq!(&bytes[0..4], &crc32(&bytes[4..]).to_le_bytes());
        assert_eq!(put("ab", "xyz").encoded_len(), 17);
    }

    #[test]
    fn tombstone_layout() {
        let r = Record::Delete { key: b"k".to_vec() };
        let bytes = enc(&r);
        assert_eq!(bytes.len(), 13);
        assert_eq!(&bytes[8..12], &[0xFF; 4]);
        assert_eq!(r.encoded_len(), 13);
        assert_eq!(r.key(), b"k");
    }

    #[test]
    fn roundtrip() {
        let recs = [
            put("key", "value"),
            put("", ""),
            Record::Put {
                key: vec![0, 255, 10],
                value: vec![13, 10, 0],
            },
            Record::Delete {
                key: b"gone".to_vec(),
            },
        ];
        for r in recs {
            let bytes = enc(&r);
            assert_eq!(decode(&bytes), Ok(Some((r.clone(), bytes.len()))));
        }
    }

    #[test]
    fn decodes_a_sequence() {
        let mut log = Vec::new();
        encode(&put("a", "1"), &mut log);
        encode(&Record::Delete { key: b"a".to_vec() }, &mut log);
        encode(&put("b", "22"), &mut log);
        let mut pos = 0;
        let mut out = Vec::new();
        while let Some((r, n)) = decode(&log[pos..]).unwrap() {
            out.push(r);
            pos += n;
        }
        assert_eq!(pos, log.len());
        assert_eq!(out.len(), 3);
        assert_eq!(out[2], put("b", "22"));
    }

    #[test]
    fn every_truncation_is_incomplete() {
        let bytes = enc(&put("hello", "world"));
        for cut in 0..bytes.len() {
            assert_eq!(decode(&bytes[..cut]), Ok(None), "cut {cut}");
        }
    }

    #[test]
    fn any_flipped_bit_is_detected() {
        let bytes = enc(&put("hello", "world"));
        for i in 0..bytes.len() {
            for bit in 0..8 {
                let mut bad = bytes.clone();
                bad[i] ^= 1 << bit;
                let r = decode(&bad);
                assert!(
                    !matches!(r, Ok(Some((ref rec, _))) if *rec == put("hello", "world")),
                    "flip at byte {i} bit {bit} went unnoticed: {r:?}"
                );
            }
        }
        let mut bad = bytes.clone();
        bad[14] ^= 0x20;
        assert_eq!(decode(&bad), Err(DecodeError::Corrupt));
    }

    #[test]
    fn huge_length_fields_are_rejected() {
        let mut bytes = enc(&put("k", "v"));
        bytes[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(decode(&bytes), Err(DecodeError::TooLarge));
        let mut bytes = enc(&put("k", "v"));
        bytes[8..12].copy_from_slice(&(MAX_FIELD_LEN + 1).to_le_bytes());
        assert_eq!(decode(&bytes), Err(DecodeError::TooLarge));
    }
}
