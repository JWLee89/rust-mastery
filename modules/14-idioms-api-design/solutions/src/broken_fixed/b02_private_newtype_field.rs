// FIXED. E0423/E0616 are the newtype doing its job: outside `net`, nobody can write `Port(0)`
// or read `.0`. Go through the smart constructor and the getter instead. Making the field `pub`
// would "fix" the error and destroy the guarantee that every `Port` is non-zero.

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
    Port::new(n) // validation can't be skipped
}

pub fn describe(p: Port) -> String {
    format!("port {}", p.get())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_is_rejected() {
        assert_eq!(parse_port("0"), None);
        assert_eq!(parse_port("80").map(describe).as_deref(), Some("port 80"));
    }
}
