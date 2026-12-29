//! # ex07 — RESP2 frame parser and encoder (incremental, zero panics on bad input)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** implement the wire protocol of Redis (capstone 3). A frame is one of:
//!
//! ```text
//!   +OK\r\n                       Simple("OK")
//!   -ERR boom\r\n                 Error("ERR boom")
//!   :42\r\n                       Integer(42)
//!   $5\r\nhello\r\n               Bulk(Some(b"hello"))      binary-safe, length-prefixed
//!   $-1\r\n                       Bulk(None)                the RESP2 "null"
//!   *2\r\n$3\r\nGET\r\n$1\r\nk\r\n Array(Some([Bulk("GET"), Bulk("k")]))
//!   *-1\r\n                       Array(None)
//! ```
//!
//! The parser must be **incremental**: TCP delivers bytes in arbitrary chunks, so
//! `parse(buf)` returns `Ok(None)` when `buf` holds only a prefix of a frame, and
//! `Ok(Some((frame, consumed)))` when a full frame is present. It must never panic or
//! allocate unboundedly on hostile input (a network parser is an attack surface).
//!
//! **Concepts:** cursor-based parsing over `&[u8]`, distinguishing *incomplete* from
//! *invalid* (`Result<Option<T>, E>`), recursion with a depth limit, length limits, a
//! buffering `Decoder` that accumulates reads and drains consumed bytes.
//!
//! **Hints (progressive):**
//! 1. Helper `read_line(buf, pos) -> Option<(&[u8], usize)>`: finds `\r\n` starting at `pos`,
//!    returns the line (without CRLF) and the position after it. `None` = incomplete.
//! 2. Helper `parse_int(line) -> Result<i64, RespError>`: `std::str::from_utf8` + `parse`.
//! 3. `parse_at(buf, pos, depth) -> Result<Option<(Frame, usize)>, RespError>` is the recursive
//!    core; `parse(buf)` calls it with `pos = 0`. Use `?` for errors and a `let Some(..) else
//!    { return Ok(None) }` for incompleteness.
//! 4. For a bulk string of length `n` you need `n + 2` more bytes, and the last two must be
//!    `\r\n` (else `InvalidFrame`).
//!
//! **Run:** `cargo test -p m15-exercises ex07`

use std::fmt;

/// Hard limits, as in real Redis (`proto-max-bulk-len` defaults to 512 MB).
pub const MAX_BULK_LEN: i64 = 512 * 1024 * 1024;
pub const MAX_ARRAY_LEN: i64 = 1024 * 1024;
pub const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    Simple(String),
    Error(String),
    Integer(i64),
    Bulk(Option<Vec<u8>>),
    Array(Option<Vec<Frame>>),
}

impl Frame {
    /// Convenience constructor used by tests and by the command layer.
    pub fn bulk(s: impl AsRef<[u8]>) -> Frame {
        Frame::Bulk(Some(s.as_ref().to_vec()))
    }

    /// Builds the array-of-bulk-strings shape every client command uses.
    pub fn command(parts: &[&str]) -> Frame {
        Frame::Array(Some(parts.iter().map(Frame::bulk).collect()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RespError {
    /// First byte of a frame is not one of `+ - : $ *`.
    InvalidPrefix(u8),
    /// A length or integer line is not a valid decimal `i64`.
    InvalidInteger,
    /// Negative length other than -1, or above the limits.
    InvalidLength(i64),
    /// Bulk payload not followed by `\r\n`, or a simple string that is not UTF-8.
    InvalidFrame,
    /// Arrays nested deeper than `MAX_DEPTH`.
    TooDeep,
}

impl fmt::Display for RespError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RespError::InvalidPrefix(b) => write!(f, "invalid frame prefix byte 0x{b:02x}"),
            RespError::InvalidInteger => f.write_str("invalid integer"),
            RespError::InvalidLength(n) => write!(f, "invalid length {n}"),
            RespError::InvalidFrame => f.write_str("malformed frame"),
            RespError::TooDeep => f.write_str("frame nested too deeply"),
        }
    }
}

impl std::error::Error for RespError {}

type ParseResult = Result<Option<(Frame, usize)>, RespError>;

/// Parses one frame from the start of `buf`.
pub fn parse(buf: &[u8]) -> ParseResult {
    parse_at(buf, 0, 0)
}

fn read_line(buf: &[u8], pos: usize) -> Option<(&[u8], usize)> {
    // `windows(2)` scan: simple and fast enough; `memchr` for b'\r' is the optimized version.
    let rel = buf.get(pos..)?.windows(2).position(|w| w == b"\r\n")?;
    Some((&buf[pos..pos + rel], pos + rel + 2))
}

fn parse_int(line: &[u8]) -> Result<i64, RespError> {
    std::str::from_utf8(line)
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .ok_or(RespError::InvalidInteger)
}

fn parse_at(buf: &[u8], pos: usize, depth: usize) -> ParseResult {
    if depth > MAX_DEPTH {
        return Err(RespError::TooDeep);
    }
    let Some(&prefix) = buf.get(pos) else {
        return Ok(None);
    };
    if !matches!(prefix, b'+' | b'-' | b':' | b'$' | b'*') {
        // Reject immediately, even before a full line arrives: fail fast on garbage.
        return Err(RespError::InvalidPrefix(prefix));
    }
    let Some((line, mut next)) = read_line(buf, pos + 1) else {
        return Ok(None);
    };
    let frame = match prefix {
        b'+' | b'-' => {
            let s = std::str::from_utf8(line)
                .map_err(|_| RespError::InvalidFrame)?
                .to_owned();
            if prefix == b'+' {
                Frame::Simple(s)
            } else {
                Frame::Error(s)
            }
        }
        b':' => Frame::Integer(parse_int(line)?),
        b'$' => {
            let len = parse_int(line)?;
            if len == -1 {
                Frame::Bulk(None)
            } else if !(0..=MAX_BULK_LEN).contains(&len) {
                return Err(RespError::InvalidLength(len));
            } else {
                let len = len as usize; // checked non-negative and bounded above
                let end = next + len;
                if buf.len() < end + 2 {
                    return Ok(None);
                }
                if &buf[end..end + 2] != b"\r\n" {
                    return Err(RespError::InvalidFrame);
                }
                let data = buf[next..end].to_vec();
                next = end + 2;
                Frame::Bulk(Some(data))
            }
        }
        b'*' => {
            let len = parse_int(line)?;
            if len == -1 {
                Frame::Array(None)
            } else if !(0..=MAX_ARRAY_LEN).contains(&len) {
                return Err(RespError::InvalidLength(len));
            } else {
                // Don't trust `len` for `with_capacity`: a hostile "*1000000\r\n" would make
                // us allocate before seeing any element. Cap the pre-allocation.
                let mut items = Vec::with_capacity((len as usize).min(64));
                for _ in 0..len {
                    let Some((item, after)) = parse_at(buf, next, depth + 1)? else {
                        return Ok(None);
                    };
                    items.push(item);
                    next = after;
                }
                Frame::Array(Some(items))
            }
        }
        _ => unreachable!("prefix validated above"),
    };
    Ok(Some((frame, next)))
}

/// Appends the wire encoding of `frame` to `out`.
pub fn encode(frame: &Frame, out: &mut Vec<u8>) {
    use std::io::Write;
    // Writing into a Vec<u8> cannot fail, so `unwrap` on `write!` is truly unreachable;
    // we use `let _ =` to make that explicit without a panic path.
    match frame {
        Frame::Simple(s) => {
            let _ = write!(out, "+{s}\r\n");
        }
        Frame::Error(s) => {
            let _ = write!(out, "-{s}\r\n");
        }
        Frame::Integer(n) => {
            let _ = write!(out, ":{n}\r\n");
        }
        Frame::Bulk(None) => out.extend_from_slice(b"$-1\r\n"),
        Frame::Bulk(Some(data)) => {
            let _ = write!(out, "${}\r\n", data.len());
            out.extend_from_slice(data);
            out.extend_from_slice(b"\r\n");
        }
        Frame::Array(None) => out.extend_from_slice(b"*-1\r\n"),
        Frame::Array(Some(items)) => {
            let _ = write!(out, "*{}\r\n", items.len());
            for item in items {
                encode(item, out);
            }
        }
    }
}

/// Accumulates bytes from a stream and yields complete frames.
///
/// ```text
///   read() chunks:  "*2\r\n$3\r\nG"  |  "ET\r\n$1\r\nk\r\n+PI"  |  "NG\r\n"
///   buffer:         [..partial..]       [frame 1][partial]        [frame 2]
/// ```
#[derive(Debug, Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Returns the next complete frame, `Ok(None)` if more bytes are needed.
    pub fn next_frame(&mut self) -> Result<Option<Frame>, RespError> {
        match parse(&self.buf)? {
            Some((frame, used)) => {
                // `drain(..used)` shifts the remainder to the front: O(remaining). For a
                // server, a ring buffer or `bytes::BytesMut::advance` avoids the memmove.
                self.buf.drain(..used);
                Ok(Some(frame))
            }
            None => Ok(None),
        }
    }

    pub fn buffered(&self) -> usize {
        self.buf.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(f: &Frame) -> Vec<u8> {
        let mut v = Vec::new();
        encode(f, &mut v);
        v
    }

    #[test]
    fn parses_scalars() {
        assert_eq!(parse(b"+OK\r\n"), Ok(Some((Frame::Simple("OK".into()), 5))));
        assert_eq!(
            parse(b"-ERR x\r\n"),
            Ok(Some((Frame::Error("ERR x".into()), 8)))
        );
        assert_eq!(parse(b":-42\r\n"), Ok(Some((Frame::Integer(-42), 6))));
        assert_eq!(
            parse(b"$5\r\nhello\r\n"),
            Ok(Some((Frame::bulk("hello"), 11)))
        );
        assert_eq!(parse(b"$0\r\n\r\n"), Ok(Some((Frame::bulk(""), 6))));
        assert_eq!(parse(b"$-1\r\n"), Ok(Some((Frame::Bulk(None), 5))));
        assert_eq!(parse(b"*-1\r\n"), Ok(Some((Frame::Array(None), 5))));
    }

    #[test]
    fn bulk_is_binary_safe() {
        let (f, n) = parse(b"$4\r\na\r\nb\r\n").unwrap().unwrap();
        assert_eq!(f, Frame::Bulk(Some(b"a\r\nb".to_vec())));
        assert_eq!(n, 10);
    }

    #[test]
    fn parses_command_array() {
        let wire = b"*2\r\n$3\r\nGET\r\n$1\r\nk\r\n";
        let (f, n) = parse(wire).unwrap().unwrap();
        assert_eq!(f, Frame::command(&["GET", "k"]));
        assert_eq!(n, wire.len());
    }

    #[test]
    fn nested_arrays() {
        let wire = b"*2\r\n*1\r\n:1\r\n*0\r\n";
        let (f, _) = parse(wire).unwrap().unwrap();
        assert_eq!(
            f,
            Frame::Array(Some(vec![
                Frame::Array(Some(vec![Frame::Integer(1)])),
                Frame::Array(Some(vec![])),
            ]))
        );
    }

    #[test]
    fn every_strict_prefix_is_incomplete() {
        let wire = b"*3\r\n$3\r\nSET\r\n$1\r\nk\r\n$5\r\nhello\r\n";
        for cut in 0..wire.len() {
            assert_eq!(parse(&wire[..cut]), Ok(None), "cut at {cut}");
        }
        assert!(parse(wire).unwrap().is_some());
    }

    #[test]
    fn leaves_trailing_bytes() {
        let (f, n) = parse(b"+A\r\n+B\r\n").unwrap().unwrap();
        assert_eq!(f, Frame::Simple("A".into()));
        assert_eq!(n, 4);
    }

    #[test]
    fn invalid_inputs() {
        assert_eq!(parse(b"?x\r\n"), Err(RespError::InvalidPrefix(b'?')));
        assert_eq!(parse(b"GET k\r\n"), Err(RespError::InvalidPrefix(b'G')));
        assert_eq!(parse(b":abc\r\n"), Err(RespError::InvalidInteger));
        assert_eq!(parse(b"$-2\r\n"), Err(RespError::InvalidLength(-2)));
        assert_eq!(parse(b"$3\r\nabcde"), Err(RespError::InvalidFrame));
        assert_eq!(
            parse(b"*2\r\n+ok\r\n!\r\n"),
            Err(RespError::InvalidPrefix(b'!'))
        );
        assert_eq!(
            parse(b"$999999999999\r\n"),
            Err(RespError::InvalidLength(999_999_999_999))
        );
        assert_eq!(parse(b"+\xff\r\n"), Err(RespError::InvalidFrame));
    }

    #[test]
    fn huge_array_header_does_not_preallocate() {
        // Must return "incomplete" quickly rather than allocating a million slots.
        assert_eq!(parse(b"*1000000\r\n"), Ok(None));
        assert_eq!(
            parse(b"*1048577\r\n"),
            Err(RespError::InvalidLength(1_048_577))
        );
    }

    #[test]
    fn depth_limit() {
        let mut wire = Vec::new();
        for _ in 0..40 {
            wire.extend_from_slice(b"*1\r\n");
        }
        wire.extend_from_slice(b":1\r\n");
        assert_eq!(parse(&wire), Err(RespError::TooDeep));
    }

    #[test]
    fn encode_roundtrip() {
        let frames = [
            Frame::Simple("PONG".into()),
            Frame::Error("ERR nope".into()),
            Frame::Integer(i64::MIN),
            Frame::Bulk(None),
            Frame::bulk(b"\x00\x01\r\n"),
            Frame::Array(None),
            Frame::Array(Some(vec![Frame::command(&["a"]), Frame::Integer(7)])),
        ];
        for f in frames {
            let bytes = enc(&f);
            assert_eq!(parse(&bytes), Ok(Some((f.clone(), bytes.len()))), "{f:?}");
        }
        assert_eq!(enc(&Frame::command(&["PING"])), b"*1\r\n$4\r\nPING\r\n");
    }

    #[test]
    fn decoder_handles_arbitrary_chunking() {
        let mut wire = Vec::new();
        encode(&Frame::command(&["SET", "key", "value"]), &mut wire);
        encode(&Frame::Simple("PING".into()), &mut wire);
        encode(&Frame::Integer(5), &mut wire);
        for chunk in 1..=wire.len() {
            let mut d = Decoder::new();
            let mut out = Vec::new();
            for piece in wire.chunks(chunk) {
                d.feed(piece);
                while let Some(f) = d.next_frame().unwrap() {
                    out.push(f);
                }
            }
            assert_eq!(out.len(), 3, "chunk size {chunk}");
            assert_eq!(out[2], Frame::Integer(5));
            assert_eq!(d.buffered(), 0);
        }
    }
}
