// FIXED: `pub(crate)` is the narrowest visibility that reaches the crate root
// from `network::packet`. (`pub(super)` would only reach `network`.)
// Note that `packet` itself is already `pub mod` and `network` is a private
// module of the crate root — which the crate root can always see.

mod network {
    pub mod packet {
        pub(crate) fn checksum(bytes: &[u8]) -> u8 {
            bytes.iter().fold(0u8, |acc, b| acc.wrapping_add(*b))
        }
    }
}

pub fn verify(bytes: &[u8], expected: u8) -> bool {
    network::packet::checksum(bytes) == expected
}
