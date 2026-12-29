//! # ex12 — Panicking and checked APIs, and how to test both (★★)
//!
//! **Goal:** implement a `Grid` with the std-style *pair* of APIs — a
//! panicking one for "caller bug" situations (like slice indexing) and a
//! checked one returning `Option`/`Result` — then read the tests to learn
//! `#[should_panic(expected = ..)]`, tests returning `Result`, and
//! `std::panic::catch_unwind`.
//!
//! **Panic messages** (exact substrings are checked):
//! * `Grid::new`: `grid dimensions must be non-zero (got {w}x{h})`
//! * `Grid::get`: `index ({x}, {y}) out of bounds for {w}x{h} grid`
//!
//! **`GridError` Display:** `zero-sized grid ({w}x{h})`,
//! `({x}, {y}) is outside the {w}x{h} grid`.
//!
//! **Hints:**
//! 1. Row-major storage: index = `y * width + x`.
//! 2. Implement `new` in terms of `try_new` (one source of truth), and `get`
//!    in terms of `try_get`.
//! 3. `#[track_caller]` on `get` makes the panic location point at the
//!    *caller's* line, like `Vec` indexing does.
//! 4. `w * h` can overflow — use `checked_mul` in `try_new`.
//!
//! **Run:** `cargo test -p m04-exercises ex12`

use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    width: usize,
    height: usize,
    cells: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridError {
    ZeroSized {
        width: usize,
        height: usize,
    },
    TooLarge,
    OutOfBounds {
        x: usize,
        y: usize,
        width: usize,
        height: usize,
    },
}

impl fmt::Display for GridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GridError::ZeroSized { width, height } => {
                write!(f, "zero-sized grid ({width}x{height})")
            }
            GridError::TooLarge => f.write_str("grid too large"),
            GridError::OutOfBounds {
                x,
                y,
                width,
                height,
            } => {
                write!(f, "({x}, {y}) is outside the {width}x{height} grid")
            }
        }
    }
}

impl Error for GridError {}

impl Grid {
    /// Checked constructor.
    ///
    /// # Errors
    /// `ZeroSized` if either dimension is 0; `TooLarge` if `w * h` overflows.
    pub fn try_new(width: usize, height: usize) -> Result<Grid, GridError> {
        if width == 0 || height == 0 {
            return Err(GridError::ZeroSized { width, height });
        }
        let len = width.checked_mul(height).ok_or(GridError::TooLarge)?;
        Ok(Grid {
            width,
            height,
            cells: vec![0; len],
        })
    }

    /// Panicking constructor, for dimensions known to be valid (e.g. constants).
    ///
    /// # Panics
    /// If either dimension is zero or the area overflows.
    #[track_caller]
    pub fn new(width: usize, height: usize) -> Grid {
        match Grid::try_new(width, height) {
            Ok(g) => g,
            Err(GridError::ZeroSized { .. }) => {
                panic!("grid dimensions must be non-zero (got {width}x{height})")
            }
            Err(e) => panic!("{e}"),
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    fn index(&self, x: usize, y: usize) -> Option<usize> {
        // Check x and y separately: `y * width + x` alone would accept
        // (width, 0) as (0, 1) — a classic wrap-around bug.
        (x < self.width && y < self.height).then(|| y * self.width + x)
    }

    pub fn try_get(&self, x: usize, y: usize) -> Option<u8> {
        self.index(x, y).map(|i| self.cells[i])
    }

    /// # Panics
    /// If `(x, y)` is out of bounds — like slice indexing.
    #[track_caller]
    pub fn get(&self, x: usize, y: usize) -> u8 {
        match self.try_get(x, y) {
            Some(v) => v,
            None => panic!(
                "index ({x}, {y}) out of bounds for {}x{} grid",
                self.width, self.height
            ),
        }
    }

    /// # Errors
    /// `OutOfBounds` if `(x, y)` is outside the grid.
    pub fn set(&mut self, x: usize, y: usize, value: u8) -> Result<(), GridError> {
        let i = self.index(x, y).ok_or(GridError::OutOfBounds {
            x,
            y,
            width: self.width,
            height: self.height,
        })?;
        self.cells[i] = value;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic;

    // ----- tests that return Result: use `?` instead of unwrap -----

    #[test]
    fn set_then_get() -> Result<(), GridError> {
        let mut g = Grid::try_new(3, 2)?;
        g.set(2, 1, 9)?;
        g.set(0, 0, 1)?;
        assert_eq!(g.get(2, 1), 9);
        assert_eq!(g.get(0, 0), 1);
        assert_eq!(g.get(1, 1), 0);
        Ok(())
    }

    #[test]
    fn dimensions() -> Result<(), Box<dyn Error>> {
        let g = Grid::try_new(4, 5)?;
        assert_eq!((g.width(), g.height()), (4, 5));
        Ok(())
    }

    // ----- checked APIs -----

    #[test]
    fn try_new_errors() {
        assert_eq!(
            Grid::try_new(0, 3),
            Err(GridError::ZeroSized {
                width: 0,
                height: 3
            })
        );
        assert_eq!(
            Grid::try_new(3, 0),
            Err(GridError::ZeroSized {
                width: 3,
                height: 0
            })
        );
        assert_eq!(Grid::try_new(usize::MAX, 2), Err(GridError::TooLarge));
        assert_eq!(
            GridError::ZeroSized {
                width: 0,
                height: 3
            }
            .to_string(),
            "zero-sized grid (0x3)"
        );
    }

    #[test]
    fn try_get_bounds() {
        let g = Grid::new(3, 2);
        assert_eq!(g.try_get(2, 1), Some(0));
        assert_eq!(
            g.try_get(3, 0),
            None,
            "x == width must not wrap to next row"
        );
        assert_eq!(g.try_get(0, 2), None);
        assert_eq!(g.try_get(usize::MAX, usize::MAX), None);
    }

    #[test]
    fn set_out_of_bounds() {
        let mut g = Grid::new(3, 2);
        let err = g.set(3, 0, 1).unwrap_err();
        assert_eq!(
            err,
            GridError::OutOfBounds {
                x: 3,
                y: 0,
                width: 3,
                height: 2
            }
        );
        assert_eq!(err.to_string(), "(3, 0) is outside the 3x2 grid");
        assert_eq!(g, Grid::new(3, 2), "failed set must not modify the grid");
    }

    // ----- panicking APIs: #[should_panic] with an `expected` substring -----

    #[test]
    #[should_panic(expected = "grid dimensions must be non-zero (got 0x5)")]
    fn new_panics_on_zero_width() {
        let _ = Grid::new(0, 5);
    }

    #[test]
    #[should_panic(expected = "index (3, 0) out of bounds for 3x2 grid")]
    fn get_panics_out_of_bounds() {
        let g = Grid::new(3, 2);
        let _ = g.get(3, 0);
    }

    // ----- catch_unwind: inspect the panic payload programmatically -----

    #[test]
    fn panic_payload_is_the_formatted_message() {
        let result = panic::catch_unwind(|| Grid::new(2, 2).get(5, 5));
        let payload = result.expect_err("must panic");
        // `panic!` with format args produces a `String` payload
        // (a literal-only `panic!("x")` produces `&'static str`).
        let msg = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .unwrap_or("<non-string payload>");
        assert_eq!(msg, "index (5, 5) out of bounds for 2x2 grid");
    }
}
