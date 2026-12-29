//! # ex10 — Implementing `Display` (and respecting format flags)  (★★★)
//!
//! **Goal:** implement `std::fmt::Display` for your own types. `Display` is the
//! user-facing format (`{}`) and gives you `.to_string()` for free.
//!
//! **Concepts:** `impl fmt::Display`, `Formatter`, `write!`, `f.precision()`,
//! `{:.*}`, `f.pad`, the blanket `ToString` impl, newtypes (preview of module 03/06).
//!
//! **Hints:**
//! 1. Signature: `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result`.
//! 2. `write!(f, "...", args)` writes into the formatter and returns `fmt::Result`.
//! 3. `f.precision()` is `Option<usize>`; `.unwrap_or(1)`. Then `write!(f, "{:.*}°C", p, self.0)`.
//! 4. `{:02x}` gives 2-digit lowercase hex.
//! 5. For `Size`, `write!` ignores the caller's width. Build the string, then `f.pad(&s)`.
//!
//! **Run:** `cargo test -p m00-exercises ex10`

use std::fmt;

/// A temperature in degrees Celsius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Celsius(pub f64);

impl fmt::Display for Celsius {
    /// `21.0°C` by default (1 decimal); honors an explicit precision: `{:.3}` -> `21.000°C`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// An RGB colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl fmt::Display for Rgb {
    /// `Rgb(255, 128, 0)` -> `#ff8000`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A 2-D size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub w: u32,
    pub h: u32,
}

impl fmt::Display for Size {
    /// `800x600`, and the caller's width/fill/alignment apply to the whole thing:
    /// `format!("[{:>6}]", Size { w: 3, h: 4 })` -> `[   3x4]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn celsius_default_one_decimal() {
        assert_eq!(Celsius(21.0).to_string(), "21.0°C");
        assert_eq!(format!("{}", Celsius(-7.86)), "-7.9°C");
    }

    #[test]
    fn celsius_honors_precision() {
        assert_eq!(format!("{:.3}", Celsius(21.0)), "21.000°C");
        assert_eq!(format!("{:.0}", Celsius(36.6)), "37°C");
    }

    #[test]
    fn celsius_to_string_uses_display() {
        // `to_string` comes for free from the blanket `impl<T: Display> ToString for T`.
        let s: String = Celsius(0.0).to_string();
        assert_eq!(s, "0.0°C");
    }

    #[test]
    fn rgb_hex() {
        assert_eq!(Rgb(255, 128, 0).to_string(), "#ff8000");
        assert_eq!(Rgb(0, 0, 0).to_string(), "#000000");
        assert_eq!(Rgb(1, 2, 3).to_string(), "#010203");
    }

    #[test]
    fn size_plain() {
        assert_eq!(Size { w: 800, h: 600 }.to_string(), "800x600");
    }

    #[test]
    fn size_honors_width_and_alignment() {
        let s = Size { w: 3, h: 4 };
        assert_eq!(format!("[{s:>6}]"), "[   3x4]");
        assert_eq!(format!("[{s:<6}]"), "[3x4   ]");
        assert_eq!(format!("[{s:-^7}]"), "[--3x4--]");
    }
}
