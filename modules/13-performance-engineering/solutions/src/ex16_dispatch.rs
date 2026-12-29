//! # ex16 — Get dynamic dispatch out of the hot loop
//!
//! **Difficulty:** ★★
//!
//! **Goal:** `Vec<Box<dyn Shape>>` is flexible, but each element is a separate heap allocation
//! (pointer chasing, cache misses) and each `area()` is an indirect call through a vtable that
//! the optimizer cannot inline or vectorize across. Implement three faster layouts for the same
//! computation and compare: a closed `enum` (one `match`, inlinable), a generic function over a
//! homogeneous slice (monomorphized, fully inlined), and "buckets by type" (one `Vec` per
//! concrete type: SoA at the type level, no dispatch at all inside the loops).
//!
//! **Concepts:** vtables and fat pointers (`size_of::<Box<dyn Shape>>() == 16`), enum dispatch,
//! monomorphization, data-oriented "sort by type", `#[inline]`.
//!
//! **Hints (progressive):**
//! 1. `ShapeEnum::area`: `match self { ShapeEnum::Circle(c) => c.area(), ... }`. Calls to the
//!    concrete `area` methods are static and get inlined.
//! 2. `total_area_generic<S: Shape>(shapes: &[S])`: `shapes.iter().map(Shape::area).sum()`.
//! 3. `ShapeBuckets::push`: match on the enum and push into the right `Vec`. `total_area`: the
//!    generic function once per bucket. Note: summation *order* differs from the mixed list, so
//!    compare with a tolerance.
//!
//! **Run:** `cargo test -p m13-exercises ex16`
//! **Bench:** `cargo test --release -p m13-exercises ex16 -- --ignored --nocapture`

use std::f64::consts::PI;

pub trait Shape {
    fn area(&self) -> f64;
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tri {
    pub base: f64,
    pub height: f64,
}

impl Shape for Circle {
    #[inline]
    fn area(&self) -> f64 {
        PI * self.r * self.r
    }
}

impl Shape for Rect {
    #[inline]
    fn area(&self) -> f64 {
        self.w * self.h
    }
}

impl Shape for Tri {
    #[inline]
    fn area(&self) -> f64 {
        0.5 * self.base * self.height
    }
}

/// Provided: the trait-object version.
pub fn total_area_dyn(shapes: &[Box<dyn Shape>]) -> f64 {
    shapes.iter().map(|s| s.area()).sum()
}

/// A closed set of shapes: 24 bytes (the largest variant is 16 bytes, plus the tag, aligned to 8),
/// stored inline in the Vec.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShapeEnum {
    Circle(Circle),
    Rect(Rect),
    Tri(Tri),
}

impl Shape for ShapeEnum {
    #[inline]
    fn area(&self) -> f64 {
        // A jump table or a couple of compares; each arm is inlined. Compare with dyn: an
        // indirect call per element that the optimizer cannot see through.
        match self {
            ShapeEnum::Circle(c) => c.area(),
            ShapeEnum::Rect(r) => r.area(),
            ShapeEnum::Tri(t) => t.area(),
        }
    }
}

pub fn total_area_enum(shapes: &[ShapeEnum]) -> f64 {
    shapes.iter().map(Shape::area).sum()
}

/// Monomorphized: one copy of this function per concrete `S`, with `area` inlined.
pub fn total_area_generic<S: Shape>(shapes: &[S]) -> f64 {
    shapes.iter().map(Shape::area).sum()
}

/// One homogeneous Vec per type: no dispatch, no tag, contiguous data per loop.
#[derive(Debug, Clone, Default)]
pub struct ShapeBuckets {
    pub circles: Vec<Circle>,
    pub rects: Vec<Rect>,
    pub tris: Vec<Tri>,
}

impl ShapeBuckets {
    pub fn push(&mut self, s: ShapeEnum) {
        match s {
            ShapeEnum::Circle(c) => self.circles.push(c),
            ShapeEnum::Rect(r) => self.rects.push(r),
            ShapeEnum::Tri(t) => self.tris.push(t),
        }
    }

    pub fn len(&self) -> usize {
        self.circles.len() + self.rects.len() + self.tris.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn total_area(&self) -> f64 {
        // Three tight loops with no tag check and no indirect call. (The f64 sum itself stays
        // serial unless you use several accumulators: floats are not associative, see ex07.)
        total_area_generic(&self.circles)
            + total_area_generic(&self.rects)
            + total_area_generic(&self.tris)
    }
}

impl FromIterator<ShapeEnum> for ShapeBuckets {
    fn from_iter<I: IntoIterator<Item = ShapeEnum>>(iter: I) -> Self {
        let mut b = ShapeBuckets::default();
        for s in iter {
            b.push(s);
        }
        b
    }
}

// Alternative approaches:
// - The `enum_dispatch` crate generates the enum + match boilerplate from a trait.
// - Keep `dyn` at the *edges* (plugins, config-selected strategies) and call it once per batch,
//   not once per element: `fn process(&self, batch: &[Item])` on the trait amortises dispatch.

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    fn sample(n: usize) -> Vec<ShapeEnum> {
        (0..n)
            .map(|i| {
                let x = (i % 10) as f64 + 1.0;
                match i % 3 {
                    0 => ShapeEnum::Circle(Circle { r: x }),
                    1 => ShapeEnum::Rect(Rect { w: x, h: 2.0 }),
                    _ => ShapeEnum::Tri(Tri { base: x, height: 4.0 }),
                }
            })
            .collect()
    }

    fn boxed(shapes: &[ShapeEnum]) -> Vec<Box<dyn Shape>> {
        shapes
            .iter()
            .map(|s| -> Box<dyn Shape> {
                match *s {
                    ShapeEnum::Circle(c) => Box::new(c),
                    ShapeEnum::Rect(r) => Box::new(r),
                    ShapeEnum::Tri(t) => Box::new(t),
                }
            })
            .collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
    }

    #[test]
    fn enum_area_per_variant() {
        assert!(close(ShapeEnum::Circle(Circle { r: 2.0 }).area(), 4.0 * PI));
        assert_eq!(ShapeEnum::Rect(Rect { w: 3.0, h: 4.0 }).area(), 12.0);
        assert_eq!(ShapeEnum::Tri(Tri { base: 3.0, height: 4.0 }).area(), 6.0);
    }

    #[test]
    fn enum_total_equals_dyn_total_exactly() {
        // Same elements, same order => bit-identical sum.
        let s = sample(1_000);
        assert_eq!(total_area_enum(&s), total_area_dyn(&boxed(&s)));
        assert_eq!(total_area_enum(&[]), 0.0);
    }

    #[test]
    fn generic_total() {
        let rects = [Rect { w: 1.0, h: 2.0 }, Rect { w: 3.0, h: 4.0 }];
        assert_eq!(total_area_generic(&rects), 14.0);
        assert_eq!(total_area_generic::<Circle>(&[]), 0.0);
    }

    #[test]
    fn buckets_total_matches_within_tolerance() {
        let s = sample(999);
        let b: ShapeBuckets = s.iter().copied().collect();
        assert_eq!(b.len(), 999);
        assert_eq!((b.circles.len(), b.rects.len(), b.tris.len()), (333, 333, 333));
        assert!(close(b.total_area(), total_area_enum(&s)));
        assert!(ShapeBuckets::default().is_empty());
    }

    #[test]
    fn layout_facts() {
        assert_eq!(size_of::<Box<dyn Shape>>(), 16, "data ptr + vtable ptr");
        assert_eq!(size_of::<ShapeEnum>(), 24);
        assert_eq!(size_of::<Rect>(), 16);
    }

    #[test]
    #[ignore]
    fn bench_dispatch() {
        use crate::bench_util::bench;
        use std::hint::black_box;
        let s = sample(1_000_000);
        let d = boxed(&s);
        let b: ShapeBuckets = s.iter().copied().collect();
        bench("ex16 Vec<Box<dyn Shape>>", 30, || total_area_dyn(black_box(&d)));
        bench("ex16 Vec<ShapeEnum>", 30, || total_area_enum(black_box(&s)));
        bench("ex16 ShapeBuckets", 30, || black_box(&b).total_area());
    }
}
