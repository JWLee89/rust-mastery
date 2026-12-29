//! # Exercise 01 — Structs, `impl` blocks, methods and constructors (★)
//!
//! **Goal:** model a 2-D point, a rectangle and a counter with named-field structs,
//! and give them constructors (`new`, `Default`) and methods taking `self`,
//! `&self` and `&mut self`.
//!
//! **Concepts:** named-field structs, field init shorthand, `impl` blocks,
//! associated functions vs methods, associated consts, the three receivers,
//! struct update syntax (`..other`), `#[derive(Default)]`, `new` + `Default`.
//!
//! **Hints (progressive):**
//! 1. `Self { x, y }` is field-init shorthand for `Self { x: x, y: y }`.
//! 2. `f64::hypot(dx, dy)` computes `sqrt(dx*dx + dy*dy)` without overflow issues.
//! 3. `with_width` should be one line: `Self { width, ..self }`.
//! 4. Clippy's `new_without_default` lint wants a `Default` impl whenever you
//!    have a zero-argument `pub fn new()`. Make `Default` delegate to `new`
//!    (or derive it if the defaults are all zero/empty).
//!
//! **Run:** `cargo test -p m03-exercises ex01`

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    /// The point (0, 0). Replace the placeholder values.
    pub const ORIGIN: Point = Point { x: f64::NAN, y: f64::NAN };

    pub fn new(x: f64, y: f64) -> Self {
        todo!("use field init shorthand")
    }

    /// Euclidean distance.
    pub fn distance(&self, other: &Point) -> f64 {
        todo!()
    }

    pub fn translate(&mut self, dx: f64, dy: f64) {
        todo!()
    }
}

/// An axis-aligned rectangle whose `origin` is its bottom-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn new(origin: Point, width: f64, height: f64) -> Self {
        todo!()
    }

    pub fn square(origin: Point, side: f64) -> Self {
        todo!()
    }

    pub fn area(&self) -> f64 {
        todo!()
    }

    pub fn perimeter(&self) -> f64 {
        todo!()
    }

    /// Edges count as inside (inclusive bounds).
    pub fn contains(&self, p: Point) -> bool {
        todo!()
    }

    /// Can `other` fit inside `self` (ignoring position, no rotation)?
    pub fn can_hold(&self, other: &Rect) -> bool {
        todo!()
    }

    /// Scale width and height in place, keeping the origin.
    pub fn scale(&mut self, factor: f64) {
        todo!()
    }

    /// Return a copy with a new width. Use struct update syntax.
    pub fn with_width(self, width: f64) -> Self {
        todo!()
    }

    /// Return `(origin, width, height)`. Try destructuring `self` in a `let`.
    pub fn into_parts(self) -> (Point, f64, f64) {
        todo!()
    }
}

/// A counter that advances by `step`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counter {
    count: u64,
    step: u64,
}

impl Counter {
    /// Starts at 0 with step 1.
    pub fn new() -> Self {
        todo!()
    }

    /// Starts at 0 with a custom step. Try `..Self::new()`.
    pub fn with_step(step: u64) -> Self {
        todo!()
    }

    pub fn count(&self) -> u64 {
        todo!()
    }

    /// Advances by `step` and returns the new count. Saturate at `u64::MAX`.
    pub fn tick(&mut self) -> u64 {
        todo!()
    }

    pub fn reset(&mut self) {
        todo!()
    }
}

// TODO: implement `Default` for `Counter` so that `Counter::default() == Counter::new()`.
// (Can you derive it? Why not?)
impl Default for Counter {
    fn default() -> Self {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    #[test]
    fn point_new_and_origin() {
        let p = Point::new(3.0, -4.0);
        assert_eq!(p, Point { x: 3.0, y: -4.0 });
        assert_eq!(Point::ORIGIN, Point::default());
    }

    #[test]
    fn point_distance_is_symmetric() {
        let a = Point::new(0.0, 0.0);
        let b = Point::new(3.0, 4.0);
        assert!((a.distance(&b) - 5.0).abs() < EPS);
        assert!((b.distance(&a) - 5.0).abs() < EPS);
        assert_eq!(a.distance(&a), 0.0);
    }

    #[test]
    fn point_translate_mutates_in_place() {
        let mut p = Point::new(1.0, 1.0);
        p.translate(2.0, -3.0);
        assert_eq!(p, Point::new(3.0, -2.0));
    }

    #[test]
    fn rect_area_perimeter() {
        let r = Rect::new(Point::ORIGIN, 3.0, 4.0);
        assert_eq!(r.area(), 12.0);
        assert_eq!(r.perimeter(), 14.0);
        let s = Rect::square(Point::new(1.0, 1.0), 2.5);
        assert_eq!(s.width, 2.5);
        assert_eq!(s.height, 2.5);
        assert_eq!(s.origin, Point::new(1.0, 1.0));
    }

    #[test]
    fn rect_default_is_zero_sized_at_origin() {
        let r = Rect::default();
        assert_eq!(r.area(), 0.0);
        assert_eq!(r.origin, Point::ORIGIN);
    }

    #[test]
    fn rect_contains_is_inclusive() {
        let r = Rect::new(Point::new(1.0, 1.0), 2.0, 2.0);
        assert!(r.contains(Point::new(1.0, 1.0)));
        assert!(r.contains(Point::new(3.0, 3.0)));
        assert!(r.contains(Point::new(2.0, 2.5)));
        assert!(!r.contains(Point::new(0.999, 2.0)));
        assert!(!r.contains(Point::new(2.0, 3.001)));
    }

    #[test]
    fn rect_can_hold() {
        let big = Rect::new(Point::ORIGIN, 10.0, 5.0);
        let small = Rect::new(Point::new(100.0, 100.0), 2.0, 5.0);
        let tall = Rect::new(Point::ORIGIN, 1.0, 6.0);
        assert!(big.can_hold(&small));
        assert!(big.can_hold(&big));
        assert!(!big.can_hold(&tall));
        assert!(!small.can_hold(&big));
    }

    #[test]
    fn rect_scale_keeps_origin() {
        let mut r = Rect::new(Point::new(1.0, 2.0), 3.0, 4.0);
        r.scale(2.0);
        assert_eq!(r, Rect::new(Point::new(1.0, 2.0), 6.0, 8.0));
    }

    #[test]
    fn rect_with_width_uses_struct_update() {
        let r = Rect::new(Point::new(1.0, 2.0), 3.0, 4.0);
        let w = r.with_width(10.0);
        assert_eq!(w, Rect::new(Point::new(1.0, 2.0), 10.0, 4.0));
        // r is Copy, so it's still usable and unchanged.
        assert_eq!(r.width, 3.0);
    }

    #[test]
    fn rect_into_parts() {
        let r = Rect::new(Point::new(1.0, 2.0), 3.0, 4.0);
        assert_eq!(r.into_parts(), (Point::new(1.0, 2.0), 3.0, 4.0));
    }

    #[test]
    fn counter_new_and_default_agree() {
        assert_eq!(Counter::new(), Counter::default());
        assert_eq!(Counter::new().count(), 0);
    }

    #[test]
    fn counter_ticks_by_step() {
        let mut c = Counter::with_step(5);
        assert_eq!(c.tick(), 5);
        assert_eq!(c.tick(), 10);
        assert_eq!(c.count(), 10);
        c.reset();
        assert_eq!(c.count(), 0);
        assert_eq!(c.tick(), 5, "reset keeps the step");
    }

    #[test]
    fn counter_default_step_is_one() {
        let mut c = Counter::default();
        c.tick();
        c.tick();
        assert_eq!(c.count(), 2);
    }

    #[test]
    fn counter_saturates() {
        let mut c = Counter::with_step(u64::MAX);
        assert_eq!(c.tick(), u64::MAX);
        assert_eq!(c.tick(), u64::MAX);
    }
}
