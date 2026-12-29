// Make it compile: in edition 2018+, paths in `use` are relative to the
// current module unless they start with `crate::`, `self::`, `super::`, or a crate name.
//
// Run: rustc --edition 2024 --crate-type lib broken/b07_unresolved_use_path.rs
// Expected error: E0432 "unresolved import `shapes`"
// Fix: correct the path inside `geometry::area` (two idiomatic options exist).

pub mod shapes {
    pub struct Rect {
        pub w: f64,
        pub h: f64,
    }
}

pub mod geometry {
    pub mod area {
        use shapes::Rect;

        pub fn of(r: &Rect) -> f64 {
            r.w * r.h
        }
    }
}
