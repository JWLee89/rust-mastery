//! b10 — E0532, E0769, E0164, E0618: using enum variants with the wrong shape
//! Tuple variants are matched with `V(..)`, struct variants with `V { .. }`,
//! unit variants with plain `V`. Fix the patterns and the constructor calls.
//! Run: rustc --edition 2024 --crate-type lib broken/b10_unit_variant_with_args.rs

pub enum Shape {
    Circle(f64),
    Rect { w: f64, h: f64 },
    Point,
}

pub fn area(s: &Shape) -> f64 {
    match s {
        Shape::Circle { r } => std::f64::consts::PI * r * r,
        Shape::Rect(w, h) => w * h,
        Shape::Point() => 0.0,
    }
}

pub fn unit() -> Shape {
    Shape::Point()
}
