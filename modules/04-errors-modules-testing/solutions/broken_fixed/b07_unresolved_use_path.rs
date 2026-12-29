// FIXED: `use` paths are relative to the current module (`geometry::area`).
// Option 1 (preferred for cross-tree paths): absolute from the crate root.
// Option 2: relative, `use super::super::shapes::Rect;` — fragile when you move
// modules around, so reserve `super::` for close relatives (e.g. tests).

pub mod shapes {
    pub struct Rect {
        pub w: f64,
        pub h: f64,
    }
}

pub mod geometry {
    pub mod area {
        use crate::shapes::Rect;

        pub fn of(r: &Rect) -> f64 {
            r.w * r.h
        }
    }
}
