//! b07 — E0308: `impl Trait` in return position is ONE concrete type, chosen by the callee.
//!
//! **Why it fails:** `-> impl Shape` means "some single type that implements `Shape`; I won't
//! tell you which". The compiler must pick that type at compile time (it is monomorphized like
//! any other type), so the two branches must agree. `Circle` and `Square` don't.
//!
//! **Fix (a) — dynamic dispatch:** `Box<dyn Shape>`. One heap allocation per shape, a vtable call
//! per `area()`. Use it when the set of types is open (plugins, user-provided types).
//!
//! **Fix (b) — enum dispatch:** an enum with one variant per shape, which implements `Shape` by
//! `match`ing. No heap, inlinable, but the set of shapes is closed (adding one edits the enum).
//! Prefer it when you own all the variants and performance matters.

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

pub fn make_dyn(round: bool, size: f64) -> Box<dyn Shape> {
    if round { Box::new(Circle(size)) } else { Box::new(Square(size)) }
}

pub enum AnyShape {
    Circle(Circle),
    Square(Square),
}

impl Shape for AnyShape {
    fn area(&self) -> f64 {
        match self {
            AnyShape::Circle(c) => c.area(),
            AnyShape::Square(s) => s.area(),
        }
    }
}

/// Now `impl Shape` works: both branches have the single type `AnyShape`.
pub fn make_enum(round: bool, size: f64) -> impl Shape {
    if round { AnyShape::Circle(Circle(size)) } else { AnyShape::Square(Square(size)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_fixes_agree() {
        for round in [true, false] {
            assert_eq!(make_dyn(round, 2.0).area(), make_enum(round, 2.0).area());
        }
        assert_eq!(make_enum(false, 3.0).area(), 9.0);
    }
}
