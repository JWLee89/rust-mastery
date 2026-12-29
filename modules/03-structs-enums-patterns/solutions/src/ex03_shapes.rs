//! # Exercise 03 — Shapes: enums as sum types (★★)
//!
//! **Goal:** model "a shape is a circle OR a rectangle OR a triangle" as an enum
//! whose variants carry different data, and write exhaustive `match`es over it.
//!
//! **Concepts:** enums with struct-like variants, exhaustive `match`,
//! destructuring in patterns, matching on `&self` and `&mut self` (default
//! binding modes), returning `Option<&T>` from a slice search.
//!
//! **Hints (progressive):**
//! 1. Circle: area = π r², perimeter = 2π r. Use `std::f64::consts::PI`.
//! 2. Triangle (sides a, b, c): Heron's formula. s = (a+b+c)/2,
//!    area = sqrt(s(s-a)(s-b)(s-c)).
//! 3. Valid = every dimension finite and > 0, and for triangles the strict
//!    triangle inequality (a + b > c for every ordering).
//! 4. In `scale(&mut self)`, `match self { Shape::Circle { radius } => ... }`
//!    gives you `radius: &mut f64`; write `*radius *= k`.
//! 5. For `largest`, keep a `best: Option<&Shape>` and only replace it when the
//!    new area is *strictly* greater, so ties keep the first.
//!
//! **Run:** `cargo test -p m03-exercises ex03`

use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Circle { radius: f64 },
    Rectangle { width: f64, height: f64 },
    Triangle { a: f64, b: f64, c: f64 },
}

impl Shape {
    /// Area. For triangles assumes `is_valid()`.
    pub fn area(&self) -> f64 {
        // `match self` (self: &Shape) would bind `radius: &f64`. Matching on
        // the place `*self` instead binds plain `f64`s: legal because every
        // field is Copy, so the bindings copy rather than move out of a borrow.
        match *self {
            Shape::Circle { radius } => PI * radius * radius,
            Shape::Rectangle { width, height } => width * height,
            Shape::Triangle { a, b, c } => {
                let s = (a + b + c) / 2.0;
                (s * (s - a) * (s - b) * (s - c)).sqrt()
            }
        }
    }

    pub fn perimeter(&self) -> f64 {
        match *self {
            Shape::Circle { radius } => 2.0 * PI * radius,
            Shape::Rectangle { width, height } => 2.0 * (width + height),
            Shape::Triangle { a, b, c } => a + b + c,
        }
    }

    /// Lower-case variant name.
    pub fn name(&self) -> &'static str {
        // `{ .. }` ignores all fields: we only care which variant it is.
        match self {
            Shape::Circle { .. } => "circle",
            Shape::Rectangle { .. } => "rectangle",
            Shape::Triangle { .. } => "triangle",
        }
    }

    pub fn is_valid(&self) -> bool {
        fn pos(x: f64) -> bool {
            x.is_finite() && x > 0.0
        }
        match *self {
            Shape::Circle { radius } => pos(radius),
            Shape::Rectangle { width, height } => pos(width) && pos(height),
            Shape::Triangle { a, b, c } => {
                pos(a) && pos(b) && pos(c) && a + b > c && a + c > b && b + c > a
            }
        }
    }

    /// Multiply every linear dimension by `k`, in place.
    pub fn scale(&mut self, k: f64) {
        // self: &mut Shape, so the default binding mode is `ref mut` and every
        // binding below is `&mut f64`.
        match self {
            Shape::Circle { radius } => *radius *= k,
            Shape::Rectangle { width, height } => {
                *width *= k;
                *height *= k;
            }
            Shape::Triangle { a, b, c } => {
                *a *= k;
                *b *= k;
                *c *= k;
            }
        }
    }
}

pub fn total_area(shapes: &[Shape]) -> f64 {
    let mut total = 0.0;
    for s in shapes {
        total += s.area();
    }
    total
    // Alternative (Module 05): shapes.iter().map(Shape::area).sum()
}

/// The shape with the largest area; ties keep the earliest. `None` if empty.
pub fn largest(shapes: &[Shape]) -> Option<&Shape> {
    let mut best: Option<&Shape> = None;
    for s in shapes {
        // `is_none_or` (stable since 1.82) reads exactly like the rule:
        // "replace if there is no best yet, or if this one is bigger".
        if best.is_none_or(|b| s.area() > b.area()) {
            best = Some(s);
        }
    }
    best
    // Note: `iter().max_by(...)` returns the LAST of equal maxima, which would
    // break the tie rule; that's why we fold by hand here.
}

/// (circles, rectangles, triangles)
pub fn count_by_kind(shapes: &[Shape]) -> (usize, usize, usize) {
    let (mut c, mut r, mut t) = (0, 0, 0);
    for s in shapes {
        match s {
            Shape::Circle { .. } => c += 1,
            Shape::Rectangle { .. } => r += 1,
            Shape::Triangle { .. } => t += 1,
        }
    }
    (c, r, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn circle_area_perimeter() {
        let c = Shape::Circle { radius: 2.0 };
        assert!(close(c.area(), 4.0 * PI));
        assert!(close(c.perimeter(), 4.0 * PI));
    }

    #[test]
    fn rectangle_area_perimeter() {
        let r = Shape::Rectangle {
            width: 3.0,
            height: 4.0,
        };
        assert!(close(r.area(), 12.0));
        assert!(close(r.perimeter(), 14.0));
    }

    #[test]
    fn triangle_heron() {
        let t = Shape::Triangle {
            a: 3.0,
            b: 4.0,
            c: 5.0,
        };
        assert!(close(t.area(), 6.0));
        assert!(close(t.perimeter(), 12.0));
        let eq = Shape::Triangle {
            a: 2.0,
            b: 2.0,
            c: 2.0,
        };
        assert!(close(eq.area(), 3f64.sqrt()));
    }

    #[test]
    fn names() {
        assert_eq!(Shape::Circle { radius: 1.0 }.name(), "circle");
        assert_eq!(
            Shape::Rectangle {
                width: 1.0,
                height: 1.0
            }
            .name(),
            "rectangle"
        );
        assert_eq!(
            Shape::Triangle {
                a: 1.0,
                b: 1.0,
                c: 1.0
            }
            .name(),
            "triangle"
        );
    }

    #[test]
    fn validity() {
        assert!(Shape::Circle { radius: 0.1 }.is_valid());
        assert!(!Shape::Circle { radius: 0.0 }.is_valid());
        assert!(!Shape::Circle { radius: -1.0 }.is_valid());
        assert!(!Shape::Circle { radius: f64::NAN }.is_valid());
        assert!(!Shape::Circle {
            radius: f64::INFINITY
        }
        .is_valid());
        assert!(!Shape::Rectangle {
            width: 1.0,
            height: 0.0
        }
        .is_valid());
        assert!(Shape::Triangle {
            a: 3.0,
            b: 4.0,
            c: 5.0
        }
        .is_valid());
        // Degenerate (collinear) triangle: 1 + 2 == 3 -> invalid (strict).
        assert!(!Shape::Triangle {
            a: 1.0,
            b: 2.0,
            c: 3.0
        }
        .is_valid());
        assert!(!Shape::Triangle {
            a: 10.0,
            b: 1.0,
            c: 1.0
        }
        .is_valid());
    }

    #[test]
    fn scale_in_place() {
        let mut shapes = [
            Shape::Circle { radius: 1.0 },
            Shape::Rectangle {
                width: 1.0,
                height: 2.0,
            },
            Shape::Triangle {
                a: 3.0,
                b: 4.0,
                c: 5.0,
            },
        ];
        for s in &mut shapes {
            s.scale(2.0);
        }
        assert_eq!(shapes[0], Shape::Circle { radius: 2.0 });
        assert_eq!(
            shapes[1],
            Shape::Rectangle {
                width: 2.0,
                height: 4.0
            }
        );
        assert!(close(shapes[2].area(), 24.0), "area scales by k^2");
    }

    #[test]
    fn total_area_sums() {
        let shapes = [
            Shape::Rectangle {
                width: 1.0,
                height: 2.0,
            },
            Shape::Triangle {
                a: 3.0,
                b: 4.0,
                c: 5.0,
            },
        ];
        assert!(close(total_area(&shapes), 8.0));
        assert_eq!(total_area(&[]), 0.0);
    }

    #[test]
    fn largest_none_when_empty() {
        assert_eq!(largest(&[]), None);
    }

    #[test]
    fn largest_picks_max_area_first_on_ties() {
        let shapes = [
            Shape::Rectangle {
                width: 2.0,
                height: 2.0,
            },
            Shape::Circle { radius: 1.0 }, // ~3.14
            Shape::Rectangle {
                width: 1.0,
                height: 4.0,
            }, // 4.0, ties with first
        ];
        let best = largest(&shapes).unwrap();
        assert!(std::ptr::eq(best, &shapes[0]), "must return the first of equal maxima");
        let shapes2 = [Shape::Circle { radius: 1.0 }, Shape::Circle { radius: 3.0 }];
        assert_eq!(largest(&shapes2), Some(&Shape::Circle { radius: 3.0 }));
    }

    #[test]
    fn counts() {
        let shapes = [
            Shape::Circle { radius: 1.0 },
            Shape::Circle { radius: 2.0 },
            Shape::Triangle {
                a: 1.0,
                b: 1.0,
                c: 1.0,
            },
        ];
        assert_eq!(count_by_kind(&shapes), (2, 0, 1));
        assert_eq!(count_by_kind(&[]), (0, 0, 0));
    }
}
