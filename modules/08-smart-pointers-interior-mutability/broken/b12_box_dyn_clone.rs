//! b12 — `Box<dyn Clone>`: a trait that is not dyn-compatible (E0038)
//!
//! Task: keep a heterogeneous list of shapes that can be duplicated.
//! Run:  rustc --edition 2024 --crate-type lib broken/b12_box_dyn_clone.rs
//!
//! Hint 1: `Clone::clone` returns `Self`. How big is `Self` behind a `dyn`? Nobody knows.
//! Hint 2: Add a method `fn box_clone(&self) -> Box<dyn Shape>` to your own trait,
//!         then `impl Clone for Box<dyn Shape>` using it.

pub trait Shape: Clone {
    fn area(&self) -> f64;
}

pub fn duplicate(shapes: &[Box<dyn Shape>]) -> Vec<Box<dyn Shape>> {
    shapes.to_vec()
}
