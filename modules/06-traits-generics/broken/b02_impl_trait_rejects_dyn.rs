// Make it compile: a helper that should accept BOTH a concrete shape and a `&dyn Shape`.
// Run: rustc --edition 2024 --crate-type lib broken/b02_impl_trait_rejects_dyn.rs
// Expected error: E0277 (the size for values of type `dyn Shape` cannot be known at compilation time)
// Goal: change ONLY the signature of `describe`. Explain which hidden bound was the problem.

pub trait Shape {
    fn area(&self) -> f64;
}

pub struct Square(pub f64);

impl Shape for Square {
    fn area(&self) -> f64 {
        self.0 * self.0
    }
}

pub fn describe(s: &impl Shape) -> String {
    format!("area = {:.1}", s.area())
}

pub fn demo() -> (String, String) {
    let sq = Square(2.0);
    let d: &dyn Shape = &sq;
    (describe(&sq), describe(d))
}
