//! # ex02 — `Box<dyn Trait>` and `Box<[T]>`
//!
//! **Difficulty:** ★
//!
//! **Goal:** use `Box<dyn Trait>` for a heterogeneous collection of plugins and `Box<[T]>`
//! for a buffer that will never grow again. Then check what those pointers cost.
//!
//! **Concepts:** trait objects (fat pointer = data ptr + vtable ptr), `Vec<Box<dyn T>>`,
//! returning `Box<dyn Trait>` from a factory, `into_boxed_slice` (shrinks capacity to length,
//! drops the capacity word), `Box<str>`.
//!
//! **Hints:**
//! 1. `make_shape` matches on the `kind` string and returns `Some(Box::new(Circle { .. }))`
//!    and so on. The `Box<Circle>` coerces to `Box<dyn Shape>` automatically (unsized coercion).
//! 2. `largest` wants a reference into the vector: `shapes.iter().max_by(...)` with
//!    `f64::total_cmp`, then `.map(|b| b.as_ref())` (or `&**b`).
//! 3. `freeze` is `v.into_boxed_slice()`; `Vec::shrink_to_fit` + drop of the capacity word.
//!
//! **Run:** `cargo test -p m08-exercises ex02`

use std::f64::consts::PI;

pub trait Shape {
    fn area(&self) -> f64;
    fn name(&self) -> &'static str;
}

#[derive(Debug)]
pub struct Circle {
    pub r: f64,
}
#[derive(Debug)]
pub struct Rect {
    pub w: f64,
    pub h: f64,
}
#[derive(Debug)]
pub struct Square {
    pub side: f64,
}

impl Shape for Circle {
    fn area(&self) -> f64 {
        PI * self.r * self.r
    }
    fn name(&self) -> &'static str {
        "circle"
    }
}
impl Shape for Rect {
    fn area(&self) -> f64 {
        self.w * self.h
    }
    fn name(&self) -> &'static str {
        "rect"
    }
}
impl Shape for Square {
    fn area(&self) -> f64 {
        self.side * self.side
    }
    fn name(&self) -> &'static str {
        "square"
    }
}

/// Factory: `"circle"` uses `dims[0]` as radius, `"rect"` uses `dims[0], dims[1]`,
/// `"square"` uses `dims[0]`. Unknown kind or too few dims → `None`.
pub fn make_shape(kind: &str, dims: &[f64]) -> Option<Box<dyn Shape>> {
    // Each arm produces a different concrete `Box<T>`; the return type forces an unsized
    // coercion `Box<T> -> Box<dyn Shape>`, which attaches T's vtable pointer.
    match (kind, dims) {
        ("circle", [r, ..]) => Some(Box::new(Circle { r: *r })),
        ("rect", [w, h, ..]) => Some(Box::new(Rect { w: *w, h: *h })),
        ("square", [s, ..]) => Some(Box::new(Square { side: *s })),
        _ => None,
    }
}

/// Sum of all areas.
pub fn total_area(shapes: &[Box<dyn Shape>]) -> f64 {
    // Each `s.area()` is a dynamic call: load the fn pointer from the vtable, call it.
    shapes.iter().map(|s| s.area()).sum()
}

/// The shape with the largest area, or `None` if the slice is empty.
pub fn largest(shapes: &[Box<dyn Shape>]) -> Option<&dyn Shape> {
    shapes
        .iter()
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        // `&Box<dyn Shape>` -> `&dyn Shape`: hand out the trait object, not our container.
        .map(|b| b.as_ref())
}

/// Names of all shapes, in order.
pub fn names(shapes: &[Box<dyn Shape>]) -> Vec<&'static str> {
    shapes.iter().map(|s| s.name()).collect()
}

/// Turns a growable `Vec` into a fixed-size boxed slice (pointer + length, no capacity).
pub fn freeze(v: Vec<u32>) -> Box<[u32]> {
    // Reallocates only if capacity > len (to shrink), otherwise it's free.
    v.into_boxed_slice()
}

/// Turns a `String` into a `Box<str>`: 16 bytes instead of 24, good for many immutable strings.
pub fn freeze_str(s: String) -> Box<str> {
    s.into_boxed_str()
}

/// Returns `(size_of Box<Circle>, size_of Box<dyn Shape>, size_of Box<[u32]>, size_of Vec<u32>)`
/// on the current target. Predict before you run.
pub fn pointer_sizes() -> (usize, usize, usize, usize) {
    use std::mem::size_of;
    (
        size_of::<Box<Circle>>(),
        size_of::<Box<dyn Shape>>(),
        size_of::<Box<[u32]>>(),
        size_of::<Vec<u32>>(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zoo() -> Vec<Box<dyn Shape>> {
        vec![
            make_shape("circle", &[1.0]).unwrap(),
            make_shape("rect", &[2.0, 3.0]).unwrap(),
            make_shape("square", &[2.0]).unwrap(),
        ]
    }

    #[test]
    fn factory_rejects_bad_input() {
        assert!(make_shape("triangle", &[1.0]).is_none());
        assert!(make_shape("rect", &[1.0]).is_none());
        assert!(make_shape("circle", &[]).is_none());
    }

    #[test]
    fn total_area_sums_dynamically() {
        let z = zoo();
        assert!((total_area(&z) - (PI + 6.0 + 4.0)).abs() < 1e-9);
        assert_eq!(total_area(&[]), 0.0);
    }

    #[test]
    fn largest_returns_trait_object() {
        let z = zoo();
        assert_eq!(largest(&z).unwrap().name(), "rect");
        assert!(largest(&[]).is_none());
    }

    #[test]
    fn names_in_order() {
        assert_eq!(names(&zoo()), ["circle", "rect", "square"]);
    }

    #[test]
    fn freeze_keeps_contents() {
        let mut v = Vec::with_capacity(100);
        v.extend([1, 2, 3]);
        let b = freeze(v);
        assert_eq!(&*b, &[1, 2, 3]);
        assert_eq!(b.len(), 3);
        let s = freeze_str(String::from("héllo"));
        assert_eq!(&*s, "héllo");
    }

    #[test]
    fn pointer_sizes_match_layout() {
        let w = std::mem::size_of::<usize>();
        assert_eq!(pointer_sizes(), (w, 2 * w, 2 * w, 3 * w));
    }
}
