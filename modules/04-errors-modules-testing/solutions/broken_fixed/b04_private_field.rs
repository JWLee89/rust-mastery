// FIXED: keep the field private and add a validating constructor. Because the
// only way to obtain a `Temperature` is `new` (or `FREEZING`), every value in
// the program satisfies the invariant: "parse, don't validate".

pub mod units {
    use std::fmt;

    #[derive(Debug, Clone, Copy)]
    pub struct Temperature {
        celsius: f64,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct BelowAbsoluteZero(pub f64);

    impl fmt::Display for BelowAbsoluteZero {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{} °C is below absolute zero", self.0)
        }
    }

    impl std::error::Error for BelowAbsoluteZero {}

    impl Temperature {
        /// A constant needs no runtime check: we can see it's valid.
        pub const FREEZING: Temperature = Temperature { celsius: 0.0 };

        pub fn new(celsius: f64) -> Result<Temperature, BelowAbsoluteZero> {
            // `!(x >= min)` also rejects NaN, which `x < min` would let through.
            if !(celsius >= -273.15) {
                return Err(BelowAbsoluteZero(celsius));
            }
            Ok(Temperature { celsius })
        }

        pub fn celsius(&self) -> f64 {
            self.celsius
        }
    }
}

pub fn freezing() -> units::Temperature {
    units::Temperature::FREEZING
}
