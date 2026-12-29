//! # ex05 — `Debug`, `{:?}` and `{:#?}`  (★ warmup)
//!
//! **Goal:** know exactly what derived `Debug` prints (single-line and pretty),
//! and write a manual `Debug` impl that redacts a secret.
//!
//! **Concepts:** `#[derive(Debug)]`, `{:?}` vs `{:#?}`, `fmt::Debug`,
//! `Formatter::debug_struct`, raw strings `r#"..."#`.
//!
//! **Hints:**
//! 1. `format!("{p:?}")` and `format!("{p:#?}")`.
//! 2. For `predicted_pretty_circle`, write your prediction BEFORE running anything.
//!    Pretty Debug indents 4 spaces per level and puts a trailing comma after every field.
//! 3. For `Secret`: `f.debug_struct("Secret").field("user", &self.user).field("password", &"***").finish()`.
//!
//! **Run:** `cargo test -p m00-exercises ex05`

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug)]
pub enum Shape {
    Circle { center: Point, radius: u32 },
    Unit,
}

/// Returns the single-line Debug form, e.g. `Point { x: 1, y: -2 }`.
pub fn debug_line(p: &Point) -> String {
    todo!()
}

/// Returns the pretty-printed Debug form.
pub fn debug_pretty(p: &Point) -> String {
    todo!()
}

/// Returns the Debug form of a slice of points.
pub fn debug_points(ps: &[Point]) -> String {
    todo!()
}

/// Predict, character for character, the output of
/// `format!("{:#?}", Shape::Circle { center: Point { x: 1, y: 2 }, radius: 3 })`.
/// Do not run it first!
pub fn predicted_pretty_circle() -> &'static str {
    todo!()
}

/// A credential that must never leak its password into logs.
pub struct Secret {
    pub user: String,
    pub password: String,
}

impl fmt::Debug for Secret {
    /// Must print `Secret { user: "<user>", password: "***" }` (and the
    /// equivalent multi-line form for `{:#?}`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_line_format() {
        assert_eq!(debug_line(&Point { x: 1, y: -2 }), "Point { x: 1, y: -2 }");
    }

    #[test]
    fn debug_pretty_format() {
        assert_eq!(
            debug_pretty(&Point { x: 3, y: 4 }),
            "Point {\n    x: 3,\n    y: 4,\n}"
        );
    }

    #[test]
    fn debug_points_format() {
        let ps = vec![Point { x: 0, y: 0 }, Point { x: 1, y: 1 }];
        assert_eq!(
            debug_points(&ps),
            "[Point { x: 0, y: 0 }, Point { x: 1, y: 1 }]"
        );
        assert_eq!(debug_points(&[]), "[]");
    }

    #[test]
    fn prediction_matches_reality() {
        let s = Shape::Circle {
            center: Point { x: 1, y: 2 },
            radius: 3,
        };
        assert_eq!(predicted_pretty_circle(), format!("{s:#?}"));
    }

    #[test]
    fn unit_variant_debug() {
        assert_eq!(format!("{:?}", Shape::Unit), "Unit");
    }

    #[test]
    fn secret_is_redacted() {
        let s = Secret {
            user: "jay".to_string(),
            password: "hunter2".to_string(),
        };
        let out = format!("{s:?}");
        assert_eq!(out, r#"Secret { user: "jay", password: "***" }"#);
        assert!(!out.contains("hunter2"));
    }

    #[test]
    fn secret_pretty_is_redacted_too() {
        let s = Secret {
            user: "jay".to_string(),
            password: "hunter2".to_string(),
        };
        let out = format!("{s:#?}");
        assert_eq!(
            out,
            "Secret {\n    user: \"jay\",\n    password: \"***\",\n}"
        );
    }
}
