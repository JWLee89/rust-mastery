// Make it compile: a re-export can't make an item *more* visible than it is.
//
// Run: rustc --edition 2024 --crate-type lib broken/b09_reexport_private_item.rs
// Expected error: E0364 "`parse_header` is only public within the crate, and cannot be re-exported outside"
// Fix: the crate wants `parse_header` in its public API at the root
//      (`mycrate::parse_header`) while keeping `wire` a private module.
//      Change ONE visibility so the re-export works.

mod wire {
    pub(crate) fn parse_header(bytes: &[u8]) -> Option<u8> {
        bytes.first().copied()
    }
}

pub use wire::parse_header;
