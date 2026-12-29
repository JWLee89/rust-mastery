//! # ex01 — Shapes: one trait, two dispatch strategies
//!
//! **Difficulty:** ★ (warmup)
//!
//! **Goal:** Define a `Shape` trait, implement it for `Circle`, `Rect` and `Triangle`, then
//! write the *same* aggregate twice: once with generics (static dispatch, monomorphized) and once
//! with trait objects (dynamic dispatch through a vtable).
//!
//! **Concepts:** traits as contracts, default methods, `impl Trait` in argument position,
//! `&[S]` with `S: Shape` vs `&[Box<dyn Shape>]`, heterogeneous collections.
//!
//! **Hints (progressive):**
//! 1. `total_area_generic` can only hold *one* concrete shape type per slice. That's the point.
//! 2. `total_area_dyn` can mix shapes because every element is the same type: `Box<dyn Shape>`.
//! 3. `Iterator::sum` works on `f64`. `max_by` needs a comparator; `f64::total_cmp` gives a total order.
//! 4. A default method can call required methods: `describe` only needs `name` and `area`.
//!
//! **Run:** `cargo test -p m06-exercises ex01`

use std::f64::consts::PI;

/// The contract every shape fulfils.
pub trait Shape {
    /// Area in square units.
    fn area(&self) -> f64;
    /// Perimeter in units.
    fn perimeter(&self) -> f64;
    /// Short lowercase name, e.g. `"circle"`.
    fn name(&self) -> &'static str;

    /// Default method: `"<name> with area <area:.2>"`, e.g. `"circle with area 3.14"`.
    /// Implementors get this for free but may override it.
    fn describe(&self) -> String {
        // Default methods may call the *required* methods: the trait knows they exist.
        format!("{} with area {:.2}", self.name(), self.area())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    pub r: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub w: f64,
    pub h: f64,
}

/// A triangle given by its three side lengths (assume they form a valid triangle).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    pub a: f64,
    pub b: f64,
    pub c: f64,
}

impl Shape for Circle {
    fn area(&self) -> f64 {
        PI * self.r * self.r
    }
    fn perimeter(&self) -> f64 {
        2.0 * PI * self.r
    }
    fn name(&self) -> &'static str {
        "circle"
    }
}

impl Shape for Rect {
    fn area(&self) -> f64 {
        self.w * self.h
    }
    fn perimeter(&self) -> f64 {
        2.0 * (self.w + self.h)
    }
    fn name(&self) -> &'static str {
        "rect"
    }
    /// Override the default: a square is worth calling out.
    /// Must produce `"square with area X"` when `w == h`, else fall back to the default text.
    fn describe(&self) -> String {
        // Exact float equality is fine here: we only care about literally-equal sides.
        #[allow(clippy::float_cmp)]
        let label = if self.w == self.h { "square" } else { self.name() };
        format!("{label} with area {:.2}", self.area())
    }
}

impl Shape for Triangle {
    fn area(&self) -> f64 {
        // Heron's formula.
        let s = self.perimeter() / 2.0;
        (s * (s - self.a) * (s - self.b) * (s - self.c)).sqrt()
    }
    fn perimeter(&self) -> f64 {
        self.a + self.b + self.c
    }
    fn name(&self) -> &'static str {
        "triangle"
    }
}

/// Static dispatch: the compiler stamps out one copy per `S` (monomorphization).
/// All elements must be the *same* concrete type.
pub fn total_area_generic<S: Shape>(shapes: &[S]) -> f64 {
    // `S::area` is a direct (inlinable) call: no vtable.
    shapes.iter().map(Shape::area).sum()
}

/// Dynamic dispatch: one copy of this function; each `area()` goes through the vtable.
/// Elements may be different concrete types.
pub fn total_area_dyn(shapes: &[Box<dyn Shape>]) -> f64 {
    shapes.iter().map(|s| s.area()).sum()
}

/// Return the name of the shape with the largest area, or `None` for an empty slice.
pub fn largest_name(shapes: &[Box<dyn Shape>]) -> Option<&'static str> {
    // `f64` is only `PartialOrd` (NaN!), so `max_by_key` won't work; `total_cmp` gives an
    // IEEE-754 total order and is the idiomatic way to compare floats for sorting/max.
    shapes
        .iter()
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .map(|s| s.name())
}

/// Format `"<name>: perimeter <p:.1>"`. Must accept both `&Rect` and `&dyn Shape`.
///
/// `fn f(s: &impl Shape)` desugars to `fn f<S: Shape>(s: &S)`, and every generic parameter has an
/// implicit `S: Sized` bound, so it would reject `&dyn Shape` (`dyn Shape` is unsized).
/// Writing the generic explicitly lets us relax that with `?Sized`.
pub fn perimeter_line<S: Shape + ?Sized>(s: &S) -> String {
    format!("{}: perimeter {:.1}", s.name(), s.perimeter())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    #[test]
    fn circle_area_and_perimeter() {
        let c = Circle { r: 2.0 };
        assert!((c.area() - 4.0 * PI).abs() < EPS);
        assert!((c.perimeter() - 4.0 * PI).abs() < EPS);
        assert_eq!(c.name(), "circle");
    }

    #[test]
    fn rect_and_triangle() {
        let r = Rect { w: 3.0, h: 4.0 };
        assert!((r.area() - 12.0).abs() < EPS);
        assert!((r.perimeter() - 14.0).abs() < EPS);
        let t = Triangle { a: 3.0, b: 4.0, c: 5.0 };
        assert!((t.area() - 6.0).abs() < EPS);
        assert!((t.perimeter() - 12.0).abs() < EPS);
    }

    #[test]
    fn default_describe_is_used_by_circle_and_triangle() {
        assert_eq!(Circle { r: 1.0 }.describe(), "circle with area 3.14");
        assert_eq!(Triangle { a: 3.0, b: 4.0, c: 5.0 }.describe(), "triangle with area 6.00");
    }

    #[test]
    fn rect_overrides_describe() {
        assert_eq!(Rect { w: 2.0, h: 2.0 }.describe(), "square with area 4.00");
        assert_eq!(Rect { w: 2.0, h: 3.0 }.describe(), "rect with area 6.00");
    }

    #[test]
    fn generic_total_homogeneous() {
        let rs = [Rect { w: 1.0, h: 2.0 }, Rect { w: 3.0, h: 3.0 }];
        assert!((total_area_generic(&rs) - 11.0).abs() < EPS);
        let empty: [Circle; 0] = [];
        assert_eq!(total_area_generic(&empty), 0.0);
    }

    #[test]
    fn dyn_total_heterogeneous() {
        let shapes: Vec<Box<dyn Shape>> = vec![
            Box::new(Rect { w: 1.0, h: 2.0 }),
            Box::new(Circle { r: 1.0 }),
            Box::new(Triangle { a: 3.0, b: 4.0, c: 5.0 }),
        ];
        assert!((total_area_dyn(&shapes) - (2.0 + PI + 6.0)).abs() < EPS);
    }

    #[test]
    fn largest_name_works_and_handles_empty() {
        let shapes: Vec<Box<dyn Shape>> = vec![
            Box::new(Rect { w: 1.0, h: 2.0 }),
            Box::new(Circle { r: 10.0 }),
            Box::new(Triangle { a: 3.0, b: 4.0, c: 5.0 }),
        ];
        assert_eq!(largest_name(&shapes), Some("circle"));
        assert_eq!(largest_name(&[]), None);
    }

    #[test]
    fn perimeter_line_accepts_sized_and_dyn() {
        let r = Rect { w: 1.0, h: 1.0 };
        assert_eq!(perimeter_line(&r), "rect: perimeter 4.0");
        let d: &dyn Shape = &r;
        assert_eq!(perimeter_line(d), "rect: perimeter 4.0");
    }
}
