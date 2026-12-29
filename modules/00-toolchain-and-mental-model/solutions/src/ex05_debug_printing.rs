//! Solution: ex05 — `Debug`, `{:?}` and `{:#?}`.
//!
//! Alternative approaches: `Secret`'s Debug could use `f.debug_struct(..).finish_non_exhaustive()`
//! to print `Secret { user: "jay", .. }`, which signals "fields omitted" instead of faking a value.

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

/// Single-line Debug form.
pub fn debug_line(p: &Point) -> String {
    format!("{p:?}")
}

/// Pretty (multi-line) Debug form.
pub fn debug_pretty(p: &Point) -> String {
    format!("{p:#?}")
}

/// Debug of a slice of points.
pub fn debug_points(ps: &[Point]) -> String {
    // Slices/Vecs implement Debug whenever their elements do.
    format!("{ps:?}")
}

/// Your prediction of `format!("{:#?}", Shape::Circle { center: Point { x: 1, y: 2 }, radius: 3 })`.
pub fn predicted_pretty_circle() -> &'static str {
    // Each nesting level indents by 4 spaces, and every field — including the
    // last — gets a trailing comma in pretty mode.
    "Circle {
    center: Point {
        x: 1,
        y: 2,
    },
    radius: 3,
}"
}

/// A credential that must never leak its password into logs.
pub struct Secret {
    pub user: String,
    pub password: String,
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Hand-written Debug via the builder helpers: you get `{:?}` AND `{:#?}`
        // support for free, because the builder honors the `#` flag.
        f.debug_struct("Secret")
            .field("user", &self.user)
            .field("password", &"***")
            .finish()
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
