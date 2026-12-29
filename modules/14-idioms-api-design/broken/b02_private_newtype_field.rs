// Make it compile: the newtype's field is private, so outside code can't build an invalid Port.
//
// Run: rustc --edition 2024 --crate-type lib broken/b02_private_newtype_field.rs
// Expected error: E0423 "cannot initialize a tuple struct which contains private fields"
//                 and E0616 "field `0` of struct `Port` is private"
//
// This error is the *point* of the newtype pattern ("parse, don't validate"). Do NOT fix it by
// making the field `pub`. Fix the calling code to go through the validated API instead.

pub mod net {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Port(u16);

    impl Port {
        pub fn new(n: u16) -> Option<Port> {
            if n == 0 { None } else { Some(Port(n)) }
        }

        pub fn get(self) -> u16 {
            self.0
        }
    }
}

use net::Port;

pub fn parse_port(s: &str) -> Option<Port> {
    let n: u16 = s.parse().ok()?;
    Some(Port(n))
}

pub fn describe(p: Port) -> String {
    format!("port {}", p.0)
}
