// FIXED: make the item `pub`. The *module* `wire` stays private, so the only
// public path is the re-export `crate::parse_header` — the function is
// "public but unnameable" at its definition site. This is the standard way to
// shape a crate's public API independently of its file layout.

mod wire {
    pub fn parse_header(bytes: &[u8]) -> Option<u8> {
        bytes.first().copied()
    }
}

pub use wire::parse_header;
