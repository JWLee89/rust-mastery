// Make it compile: pick a shape at runtime.
// Run: rustc --edition 2024 --crate-type lib broken/b07_two_impl_types.rs
// Expected error: E0308 (`if` and `else` have incompatible types)
// Goal: give TWO fixes and say when you'd use each: (a) dynamic dispatch, (b) an enum that
// implements the trait itself (static dispatch, no heap). Why can't `impl Shape` work here?

pub trait Shape {
    fn area(&self) -> f64;
}

pub struct Circle(pub f64);
pub struct Square(pub f64);

impl Shape for Circle {
    fn area(&self) -> f64 {
        std::f64::consts::PI * self.0 * self.0
    }
}
impl Shape for Square {
    fn area(&self) -> f64 {
        self.0 * self.0
    }
}

pub fn make(round: bool, size: f64) -> impl Shape {
    if round { Circle(size) } else { Square(size) }
}
