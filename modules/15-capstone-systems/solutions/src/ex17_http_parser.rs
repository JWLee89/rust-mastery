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
        // Methods are case-sensitive per RFC 9110.
        Some(match s {
            "GET" => Method::Get,
            "HEAD" => Method::Head,
            "POST" => Method::Post,
            "PUT" => Method::Put,
            "DELETE" => Method::Delete,
            "OPTIONS" => Method::Options,
            "PATCH" => Method::Patch,
            _ => return None,
        })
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
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn keep_alive(&self) -> bool {
        let conn = self.header("Connection");
        let has = |token: &str| {
            conn.is_some_and(|v| v.split(',').any(|t| t.trim().eq_ignore_ascii_case(token)))
        };
        match self.version {
            Version::Http11 => !has("close"),
            Version::Http10 => has("keep-alive"),
        }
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
        match self {
            HttpError::UnsupportedVersion => 505,
            HttpError::UnsupportedTransferEncoding => 501,
            HttpError::HeadTooLarge => 431,
            HttpError::BodyTooLarge => 413,
            _ => 400,
        }
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?} (HTTP {})", self.status())
    }
}

impl std::error::Error for HttpError {}

pub fn parse_request(buf: &[u8]) -> Result<Option<(Request, usize)>, HttpError> {
    let Some(head_end) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
        return if buf.len() > MAX_HEAD {
            Err(HttpError::HeadTooLarge)
        } else {
            Ok(None)
        };
    };
    if head_end > MAX_HEAD {
        return Err(HttpError::HeadTooLarge);
    }
    let head = std::str::from_utf8(&buf[..head_end]).map_err(|_| HttpError::BadRequestLine)?;
    let mut lines = head.split("\r\n");

    // Request line: exactly three parts separated by single spaces.
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split(' ');
    let (Some(m), Some(target), Some(v), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(HttpError::BadRequestLine);
    };
    let method = Method::parse(m).ok_or(HttpError::BadRequestLine)?;
    let version = match v {
        "HTTP/1.1" => Version::Http11,
        "HTTP/1.0" => Version::Http10,
        v if v.starts_with("HTTP/") => return Err(HttpError::UnsupportedVersion),
        _ => return Err(HttpError::BadRequestLine),
    };
    if !target.starts_with('/') {
        return Err(HttpError::BadRequestLine);
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_owned(), Some(q.to_owned())),
        None => (target.to_owned(), None),
    };

    let mut headers = Vec::new();
    for line in lines {
        let (name, value) = line.split_once(':').ok_or(HttpError::BadHeader)?;
        // RFC 9112: no whitespace allowed between the field name and the colon.
        if name.is_empty() || name.contains([' ', '\t']) {
            return Err(HttpError::BadHeader);
        }
        headers.push((name.to_owned(), value.trim_matches([' ', '\t']).to_owned()));
    }

    let mut req = Request {
        method,
        path,
        query,
        version,
        headers,
        body: Vec::new(),
    };
    if req.header("Transfer-Encoding").is_some() {
        return Err(HttpError::UnsupportedTransferEncoding);
    }
    let content_length = match req.header("Content-Length") {
        None => 0,
        Some(v) => {
            // `usize::from_str` accepts a leading '+'; HTTP does not.
            if !v.bytes().all(|b| b.is_ascii_digit()) || v.is_empty() {
                return Err(HttpError::InvalidContentLength);
            }
            v.parse::<usize>().map_err(|_| HttpError::BodyTooLarge)?
        }
    };
    if content_length > MAX_BODY {
        return Err(HttpError::BodyTooLarge);
    }
    let body_start = head_end + 4;
    let total = body_start + content_length;
    if buf.len() < total {
        return Ok(None);
    }
    req.body = buf[body_start..total].to_vec();
    Ok(Some((req, total)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        505 => "HTTP Version Not Supported",
        _ => "Unknown",
    }
}

impl Response {
    pub fn new(status: u16, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: body.into(),
        }
    }

    /// Builder-style header setter (consumes and returns `self`).
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// Serializes as HTTP/1.1, always adding `Content-Length`. For a `HEAD` request the
    /// server passes `include_body = false` (same headers, no body bytes).
    pub fn to_bytes(&self, include_body: bool) -> Vec<u8> {
        use std::fmt::Write as _;
        let mut head = String::with_capacity(128);
        // Writing to a String is infallible.
        let _ = write!(
            head,
            "HTTP/1.1 {} {}\r\n",
            self.status,
            reason_phrase(self.status)
        );
        for (n, v) in &self.headers {
            let _ = write!(head, "{n}: {v}\r\n");
        }
        let _ = write!(head, "Content-Length: {}\r\n\r\n", self.body.len());
        let mut out = head.into_bytes();
        if include_body {
            out.extend_from_slice(&self.body);
        }
        out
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
