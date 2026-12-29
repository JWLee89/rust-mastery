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

/// A point in 2-D space. `Copy` because it is two `f64`s (16 bytes): cheaper to
/// copy than to chase a pointer.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    /// Associated *const*: lives in the type's namespace, usable in const contexts.
    pub const ORIGIN: Point = Point { x: 0.0, y: 0.0 };

    /// Associated function (no `self`): called as `Point::new(1.0, 2.0)`.
    pub fn new(x: f64, y: f64) -> Self {
        // Field init shorthand: parameter names match field names.
        Self { x, y }
    }

    /// `&self`: read-only access. `p.distance(&q)` auto-borrows `p`.
    pub fn distance(&self, other: &Point) -> f64 {
        // hypot is more accurate than sqrt(dx*dx + dy*dy) for extreme values.
        (self.x - other.x).hypot(self.y - other.y)
    }

    /// `&mut self`: mutate in place. Caller must have a mutable binding.
    pub fn translate(&mut self, dx: f64, dy: f64) {
        self.x += dx;
        self.y += dy;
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
        Self {
            origin,
            width,
            height,
        }
    }

    /// A second, *named* constructor. Rust has no overloading, so alternative
    /// constructors get descriptive names (`square`, `with_capacity`, `from_parts`...).
    pub fn square(origin: Point, side: f64) -> Self {
        Self::new(origin, side, side)
    }

    pub fn area(&self) -> f64 {
        self.width * self.height
    }

    pub fn perimeter(&self) -> f64 {
        2.0 * (self.width + self.height)
    }

    /// Edges count as inside (inclusive bounds).
    pub fn contains(&self, p: Point) -> bool {
        let Point { x, y } = self.origin; // destructuring a struct in a `let`
        (x..=x + self.width).contains(&p.x) && (y..=y + self.height).contains(&p.y)
    }

    /// Can `other` fit inside `self` (ignoring position, no rotation)?
    pub fn can_hold(&self, other: &Rect) -> bool {
        other.width <= self.width && other.height <= self.height
    }

    /// Scale width and height in place, keeping the origin.
    pub fn scale(&mut self, factor: f64) {
        self.width *= factor;
        self.height *= factor;
    }

    /// Takes `self` by value and returns a modified copy: the "builder-ish"
    /// style. Struct update syntax copies every field not explicitly listed.
    pub fn with_width(self, width: f64) -> Self {
        Self { width, ..self }
    }

    /// Consumes `self`. For a `Copy` type the caller can still use the original,
    /// but for non-`Copy` types `self` by value means "this method eats it".
    pub fn into_parts(self) -> (Point, f64, f64) {
        let Rect {
            origin,
            width,
            height,
        } = self;
        (origin, width, height)
    }
}

/// A counter that advances by `step`. Not `Copy`: copying a counter
/// silently would be a logic bug waiting to happen (two counters diverge).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counter {
    count: u64, // private: invariants are maintained by methods
    step: u64,
}

impl Counter {
    /// Starts at 0 with step 1.
    pub fn new() -> Self {
        Self { count: 0, step: 1 }
    }

    /// Starts at 0 with a custom step.
    pub fn with_step(step: u64) -> Self {
        // Struct update from another constructor: only override what differs.
        Self { step, ..Self::new() }
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    /// Advances and returns the new count. Saturates instead of overflowing.
    pub fn tick(&mut self) -> u64 {
        self.count = self.count.saturating_add(self.step);
        self.count
    }

    pub fn reset(&mut self) {
        self.count = 0;
    }
}

// We can't `#[derive(Default)]` here: derived Default would give step = 0.
// So implement it by hand and delegate to `new` (clippy: new_without_default).
impl Default for Counter {
    fn default() -> Self {
        Self::new()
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
