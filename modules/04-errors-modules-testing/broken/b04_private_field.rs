// Make it compile: struct fields are private even when the struct is `pub`.
//
// Run: rustc --edition 2024 --crate-type lib broken/b04_private_field.rs
// Expected error: E0451 "field `celsius` of struct `Temperature` is private"
// Fix: do NOT make the field public. Add a validating constructor instead,
//      so that the invariant (celsius >= -273.15) can never be broken.

pub mod units {
    #[derive(Debug, Clone, Copy)]
    pub struct Temperature {
        celsius: f64,
    }

    impl Temperature {
        pub fn celsius(&self) -> f64 {
            self.celsius
        }
    }
}

pub fn freezing() -> units::Temperature {
    units::Temperature { celsius: 0.0 }
}
