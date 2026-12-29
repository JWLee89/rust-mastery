//! # ex17 — HTTP/1.1 request parser and response writer (capstone 2 core)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** parse requests from a byte buffer exactly as a server reading from a
//! `TcpStream` must: **incrementally** (`Ok(None)` = need more bytes), **defensively**
//! (size limits; no panics on garbage), and **precisely** (keep-alive rules, Content-Length
//! bodies, pipelined requests). Then serialize responses.
//!
//! ```text
//!   GET /hello?x=1 HTTP/1.1\r\n          request line: METHOD SP TARGET SP VERSION
//!   Host: example.com\r\n                headers: name ":" OWS value OWS
//!   Content-Length: 5\r\n
//!   \r\n                                 empty line ends the head
//!   hello                                body: exactly Content-Length bytes
//! ```
//!
//! Rules to implement:
//! - Method: one of `GET HEAD POST PUT DELETE OPTIONS PATCH` (else `BadRequestLine`).
//! - Version: `HTTP/1.0` or `HTTP/1.1` (other `HTTP/x.y` → `UnsupportedVersion`).
//! - Target must start with `/`. Split off the query at the first `?`.
//! - Header names are case-insensitive; values are trimmed of spaces/tabs. A line without
//!   `:` or with an empty name is `BadHeader`.
//! - `Content-Length`: must be a valid non-negative integer (else `InvalidContentLength`),
//!   at most `MAX_BODY` (else `BodyTooLarge`). No header = empty body.
//! - `Transfer-Encoding` present → `UnsupportedTransferEncoding` (chunked is a stretch goal).
//! - The head (request line + headers) may be at most `MAX_HEAD` bytes: if no `\r\n\r\n`
//!   appears within that many bytes, fail with `HeadTooLarge` (slow-loris / memory defence).
//! - Keep-alive: HTTP/1.1 defaults to keep-alive unless `Connection: close`; HTTP/1.0
//!   defaults to close unless `Connection: keep-alive` (token match is case-insensitive).
//!
//! **Concepts:** `Result<Option<(T, usize)>, E>` incremental parsing (same shape as ex07 and
//! ex14: once you know it, every wire format looks alike), `split_once`, case-insensitive
//! comparisons without allocation, building responses into a `Vec<u8>`.
//!
//! **Hints (progressive):**
//! 1. Find the end of the head with `windows(4).position(|w| w == b"\r\n\r\n")`. Not found:
//!    `HeadTooLarge` if `buf.len() > MAX_HEAD`, else `Ok(None)`.
//! 2. The head must be UTF-8 for this exercise (`std::str::from_utf8`), then `split("\r\n")`.
//! 3. Body: if `buf.len() < head_end + 4 + content_length` → `Ok(None)`.
//!
//! **Run:** `cargo test -p m15-exercises ex17`

use std::fmt;

pub const MAX_HEAD: usize = 8 * 1024;
pub const MAX_BODY: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Delete,
    Options,
    Patch,
}

impl Method {
    fn parse(s: &str) -> Option<Method> {
        todo!()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    Http10,
    Http11,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub query: Option<String>,
    pub version: Version,
    /// In arrival order, original case preserved.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// First header with this name, compared case-insensitively.
    pub fn header(&self, name: &str) -> Option<&str> {
        todo!()
    }

    pub fn keep_alive(&self) -> bool {
        todo!()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpError {
    BadRequestLine,
    UnsupportedVersion,
    BadHeader,
    InvalidContentLength,
    UnsupportedTransferEncoding,
    HeadTooLarge,
    BodyTooLarge,
}

impl HttpError {
    /// The status a server should answer with before closing the connection.
    pub fn status(&self) -> u16 {
        todo!()
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?} (HTTP {})", self.status())
    }
}

impl std::error::Error for HttpError {}

pub fn parse_request(buf: &[u8]) -> Result<Option<(Request, usize)>, HttpError> {
    todo!()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub fn reason_phrase(status: u16) -> &'static str {
    todo!()
}

impl Response {
    pub fn new(status: u16, body: impl Into<Vec<u8>>) -> Self {
        todo!()
    }

    /// Builder-style header setter (consumes and returns `self`).
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        todo!()
    }

    /// Serializes as HTTP/1.1, always adding `Content-Length`. For a `HEAD` request the
    /// server passes `include_body = false` (same headers, no body bytes).
    pub fn to_bytes(&self, include_body: bool) -> Vec<u8> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(raw: &str) -> (Request, usize) {
        parse_request(raw.as_bytes()).unwrap().unwrap()
    }

    fn parse_err(raw: &str) -> HttpError {
        parse_request(raw.as_bytes()).unwrap_err()
    }

    #[test]
    fn simple_get() {
        let raw = "GET /hello?x=1&y=2 HTTP/1.1\r\nHost: example.com\r\nAccept:  */* \r\n\r\n";
        let (r, n) = parse_ok(raw);
        assert_eq!(n, raw.len());
        assert_eq!(r.method, Method::Get);
        assert_eq!(r.path, "/hello");
        assert_eq!(r.query.as_deref(), Some("x=1&y=2"));
        assert_eq!(r.version, Version::Http11);
        assert_eq!(r.header("host"), Some("example.com"));
        assert_eq!(r.header("ACCEPT"), Some("*/*"));
        assert_eq!(r.header("missing"), None);
        assert!(r.body.is_empty());
    }

    #[test]
    fn post_with_body() {
        let raw = "POST /api HTTP/1.1\r\nContent-Length: 5\r\n\r\nhello";
        let (r, n) = parse_ok(raw);
        assert_eq!(r.method, Method::Post);
        assert_eq!(r.body, b"hello");
        assert_eq!(n, raw.len());
    }

    #[test]
    fn every_prefix_is_incomplete() {
        let raw = b"PUT /k HTTP/1.1\r\nContent-Length: 3\r\n\r\nabc";
        for cut in 0..raw.len() {
            assert_eq!(parse_request(&raw[..cut]), Ok(None), "cut {cut}");
        }
    }

    #[test]
    fn pipelined_requests() {
        let raw = "GET /a HTTP/1.1\r\n\r\nGET /b HTTP/1.1\r\n\r\n";
        let (r1, n1) = parse_ok(raw);
        assert_eq!(r1.path, "/a");
        let (r2, n2) = parse_request(&raw.as_bytes()[n1..]).unwrap().unwrap();
        assert_eq!(r2.path, "/b");
        assert_eq!(n1 + n2, raw.len());
    }

    #[test]
    fn keep_alive_rules() {
        let ka = |raw: &str| parse_ok(raw).0.keep_alive();
        assert!(ka("GET / HTTP/1.1\r\n\r\n"));
        assert!(!ka("GET / HTTP/1.1\r\nConnection: close\r\n\r\n"));
        assert!(!ka("GET / HTTP/1.1\r\nconnection: Upgrade, CLOSE\r\n\r\n"));
        assert!(!ka("GET / HTTP/1.0\r\n\r\n"));
        assert!(ka("GET / HTTP/1.0\r\nConnection: Keep-Alive\r\n\r\n"));
    }

    #[test]
    fn bad_request_lines() {
        assert_eq!(
            parse_err("FETCH / HTTP/1.1\r\n\r\n"),
            HttpError::BadRequestLine
        );
        assert_eq!(
            parse_err("get / HTTP/1.1\r\n\r\n"),
            HttpError::BadRequestLine
        );
        assert_eq!(parse_err("GET /\r\n\r\n"), HttpError::BadRequestLine);
        assert_eq!(
            parse_err("GET  / HTTP/1.1\r\n\r\n"),
            HttpError::BadRequestLine
        );
        assert_eq!(
            parse_err("GET / HTTP/1.1 extra\r\n\r\n"),
            HttpError::BadRequestLine
        );
        assert_eq!(
            parse_err("GET example.com HTTP/1.1\r\n\r\n"),
            HttpError::BadRequestLine
        );
        assert_eq!(
            parse_err("GET / FTP/1.0\r\n\r\n"),
            HttpError::BadRequestLine
        );
        assert_eq!(
            parse_err("GET / HTTP/2.0\r\n\r\n"),
            HttpError::UnsupportedVersion
        );
        assert_eq!(
            parse_request(b"GET /\xff HTTP/1.1\r\n\r\n"),
            Err(HttpError::BadRequestLine)
        );
    }

    #[test]
    fn bad_headers() {
        assert_eq!(
            parse_err("GET / HTTP/1.1\r\nNoColon\r\n\r\n"),
            HttpError::BadHeader
        );
        assert_eq!(
            parse_err("GET / HTTP/1.1\r\n: empty\r\n\r\n"),
            HttpError::BadHeader
        );
        assert_eq!(
            parse_err("GET / HTTP/1.1\r\nHost : x\r\n\r\n"),
            HttpError::BadHeader
        );
        let (r, _) = parse_ok("GET / HTTP/1.1\r\nX-Empty:\r\nX-Time: 12:30:00\r\n\r\n");
        assert_eq!(r.header("x-empty"), Some(""));
        assert_eq!(
            r.header("x-time"),
            Some("12:30:00"),
            "split at the FIRST colon"
        );
    }

    #[test]
    fn content_length_validation() {
        let cl = |v: &str| parse_err(&format!("POST / HTTP/1.1\r\nContent-Length: {v}\r\n\r\n"));
        assert_eq!(cl("abc"), HttpError::InvalidContentLength);
        assert_eq!(cl("-1"), HttpError::InvalidContentLength);
        assert_eq!(cl("+5"), HttpError::InvalidContentLength);
        assert_eq!(cl(""), HttpError::InvalidContentLength);
        assert_eq!(cl("1048577"), HttpError::BodyTooLarge);
        assert_eq!(cl("99999999999999999999999"), HttpError::BodyTooLarge);
        assert_eq!(
            parse_err("POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n"),
            HttpError::UnsupportedTransferEncoding
        );
    }

    #[test]
    fn head_size_limit() {
        let mut raw = b"GET / HTTP/1.1\r\nX-Pad: ".to_vec();
        raw.resize(MAX_HEAD, b'a');
        assert_eq!(parse_request(&raw), Ok(None), "at the limit: still waiting");
        raw.push(b'a');
        assert_eq!(parse_request(&raw), Err(HttpError::HeadTooLarge));
    }

    #[test]
    fn error_statuses() {
        assert_eq!(HttpError::BadHeader.status(), 400);
        assert_eq!(HttpError::HeadTooLarge.status(), 431);
        assert_eq!(HttpError::BodyTooLarge.status(), 413);
        assert_eq!(HttpError::UnsupportedVersion.status(), 505);
    }

    #[test]
    fn response_serialization() {
        let r = Response::new(200, "hi").with_header("Content-Type", "text/plain");
        assert_eq!(
            r.to_bytes(true),
            b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\nhi"
        );
        assert_eq!(
            r.to_bytes(false),
            b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\n"
        );
        assert_eq!(
            Response::new(404, Vec::new()).to_bytes(true),
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n"
        );
    }

    #[test]
    fn response_roundtrips_through_a_client_view() {
        let bytes = Response::new(201, b"{\"id\":7}".to_vec()).to_bytes(true);
        let text = String::from_utf8(bytes).unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 201 Created\r\n"));
        assert!(head.contains("Content-Length: 8"));
        assert_eq!(body, "{\"id\":7}");
    }
}
