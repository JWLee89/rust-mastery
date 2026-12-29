// Make it compile: a length tagged with its unit at the type level.
// Run: rustc --edition 2024 --crate-type lib broken/b05_unused_param.rs
// Expected error: E0392 (type parameter `U` is never used)
// Goal: keep `U` as a pure type-level tag that costs zero bytes at runtime
// (size_of::<Length<Meters>>() must stay 8).

pub struct Meters;

pub struct Length<U> {
    pub value: f64,
}

pub fn ten_meters() -> Length<Meters> {
    Length { value: 10.0 }
}
