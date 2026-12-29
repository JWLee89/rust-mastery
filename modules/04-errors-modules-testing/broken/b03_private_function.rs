// Make it compile: items are private to their parent module by default.
//
// Run: rustc --edition 2024 --crate-type lib broken/b03_private_function.rs
// Expected error: E0603 "function `checksum` is private"
// Fix: give `checksum` the *narrowest* visibility that makes this file compile.
//      (Hint: the caller lives in the crate root, which is `network`'s parent.)

mod network {
    pub mod packet {
        fn checksum(bytes: &[u8]) -> u8 {
            bytes.iter().fold(0u8, |acc, b| acc.wrapping_add(*b))
        }
    }
}

pub fn verify(bytes: &[u8], expected: u8) -> bool {
    network::packet::checksum(bytes) == expected
}
