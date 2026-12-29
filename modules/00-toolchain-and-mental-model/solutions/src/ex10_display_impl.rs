//! Solution: ex10 — Implementing `Display` (and respecting format flags).
//!
//! Alternative approaches: for `Celsius`, you could forward to the inner f64's
//! Display (`fmt::Display::fmt(&self.0, f)?; f.write_str("°C")`) which honors ALL
//! flags (width, sign...) — but width would then apply to the number only, not
//! the whole "21.0°C". Getting width right for the whole thing needs `f.pad(&s)`
//! after formatting into a String (one allocation).

use std::fmt;

/// A temperature in degrees Celsius (a "newtype" around f64).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Celsius(pub f64);

impl fmt::Display for Celsius {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The Formatter carries the caller's flags: `{:.3}` sets precision Some(3).
        // Default to 1 decimal when the caller didn't ask for anything.
        let precision = f.precision().unwrap_or(1);
        // `{:.*}` takes the precision from the argument list (two args: precision, value).
        write!(f, "{:.*}°C", precision, self.0)
    }
}

/// An RGB colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // `write!` into the formatter: no intermediate String allocation.
        write!(f, "#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

/// A 2-D size that should honor width/alignment as a single unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub w: u32,
    pub h: u32,
}

impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // `write!(f, ...)` would ignore the caller's width. `f.pad` applies the
        // caller's width/fill/alignment to the whole string. Costs one small allocation.
        let s = format!("{}x{}", self.w, self.h);
        f.pad(&s)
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
