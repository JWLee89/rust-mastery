//! # Exercise 08 — The pattern toolbox (★★)
//!
//! **Goal:** use every pattern form at least once: literals, ranges, `@`
//! bindings, or-patterns, guards, nested enum/struct destructuring, tuple
//! patterns, wildcards, and `matches!`.
//!
//! **Concepts:** `a..=b` range patterns (and half-open `a..`), `name @ pattern`,
//! `A | B`, `if` guards, nested destructuring, `matches!`, exhaustiveness on
//! integers (the compiler knows every `u8`/`u16` value!).
//!
//! **Hints (progressive):**
//! 1. `age_group`: `0..=1`, `2..=12`, `13..=19`, `20..=64`, `65..`.
//! 2. `classify`: put the vowel arm *before* the letter arm. Use
//!    `c @ ('a'..='z' | 'A'..='Z')` to bind and test at once.
//! 3. `quadrant`: `(0, 0)`, `(0, _)`, `(_, 0)`, then guards `(x, y) if x > 0 && y > 0`.
//!    Can you avoid guards entirely with range patterns like `1..`? (Try it!)
//! 4. `describe`: patterns nest: `Message::ChangeColor(Color::Rgb(r, g, b))`,
//!    `Message::Move { x: 0, y: 0 }`, `Message::Write(text) if text.is_empty()`.
//!
//! **Run:** `cargo test -p m03-exercises ex08`

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgeGroup {
    Infant,
    Child,
    Teen,
    Adult,
    Senior,
}

pub fn age_group(age: u32) -> AgeGroup {
    // Integer ranges are checked for exhaustiveness: if you delete `65..`
    // the compiler reports `u32::MAX` (or a range) as not covered (E0004).
    match age {
        0..=1 => AgeGroup::Infant,
        2..=12 => AgeGroup::Child,
        13..=19 => AgeGroup::Teen,
        20..=64 => AgeGroup::Adult,
        65.. => AgeGroup::Senior,
    }
}

/// 1xx "informational", 2xx "success", 3xx "redirection", 4xx "client error",
/// 5xx "server error", anything else "invalid".
pub fn http_class(code: u16) -> &'static str {
    match code {
        100..=199 => "informational",
        200..=299 => "success",
        300..=399 => "redirection",
        400..=499 => "client error",
        500..=599 => "server error",
        _ => "invalid",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharKind {
    /// Holds the vowel lower-cased.
    Vowel(char),
    /// Holds the consonant lower-cased.
    Consonant(char),
    Digit(u32),
    Whitespace,
    Other,
}

/// ASCII letters only count as vowels/consonants (a e i o u are vowels).
pub fn classify(c: char) -> CharKind {
    match c {
        // Or-pattern of literals; arm order matters: vowels before letters.
        'a' | 'e' | 'i' | 'o' | 'u' | 'A' | 'E' | 'I' | 'O' | 'U' => {
            CharKind::Vowel(c.to_ascii_lowercase())
        }
        // `@` binds the matched value while also testing it against a pattern.
        l @ ('a'..='z' | 'A'..='Z') => CharKind::Consonant(l.to_ascii_lowercase()),
        // char is a `u32` under the hood; the digit value is the offset from '0'.
        d @ '0'..='9' => CharKind::Digit(d as u32 - '0' as u32),
        // Guards can call arbitrary code; here: Unicode whitespace.
        w if w.is_whitespace() => CharKind::Whitespace,
        _ => CharKind::Other,
    }
}

/// "origin", "x-axis", "y-axis", or "I"/"II"/"III"/"IV" (counter-clockwise from +x,+y).
pub fn quadrant(p: (i32, i32)) -> &'static str {
    // No guards needed: range patterns over i32 are exhaustive-checked too.
    match p {
        (0, 0) => "origin",
        (_, 0) => "x-axis",
        (0, _) => "y-axis",
        (1.., 1..) => "I",
        (..0, 1..) => "II",
        (..0, ..0) => "III",
        (1.., ..0) => "IV",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

pub fn is_weekend(d: Weekday) -> bool {
    // matches! = `match d { Sat | Sun => true, _ => false }` in one line
    // (clippy::match_like_matches_macro suggests this rewrite).
    matches!(d, Weekday::Sat | Weekday::Sun)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Color {
    Rgb(u8, u8, u8),
    Hsv { h: u16, s: u8, v: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Quit,
    Move { x: i32, y: i32 },
    Write(String),
    ChangeColor(Color),
}

/// See the tests for the exact strings.
pub fn describe(msg: &Message) -> String {
    match msg {
        Message::Quit => "quit".to_string(),
        // Literal sub-patterns inside a struct pattern.
        Message::Move { x: 0, y: 0 } => "stay".to_string(),
        Message::Move { x, y: 0 } => format!("horizontal {x}"),
        Message::Move { x: 0, y } => format!("vertical {y}"),
        Message::Move { x, y } => format!("diagonal {x},{y}"),
        // Guard on a bound field (text: &String here, default binding mode).
        Message::Write(text) if text.is_empty() => "empty write".to_string(),
        Message::Write(text) => format!("write {} bytes", text.len()),
        // Nested enum patterns, with a literal and a range inside.
        Message::ChangeColor(Color::Rgb(0, 0, 0)) => "black".to_string(),
        Message::ChangeColor(Color::Rgb(r, g, b)) if r == g && g == b => format!("gray {r}"),
        Message::ChangeColor(Color::Rgb(r, g, b)) => format!("rgb {r} {g} {b}"),
        Message::ChangeColor(Color::Hsv { h: h @ 0..=59, .. }) => format!("warm hue {h}"),
        Message::ChangeColor(Color::Hsv { h, s, v }) => format!("hsv {h} {s} {v}"),
    }
}

/// Count how many messages are moves going right (x > 0). Use `matches!` with a guard.
pub fn count_rightward(msgs: &[Message]) -> usize {
    let mut n = 0;
    for m in msgs {
        // matches! accepts a guard too: `matches!(expr, PAT if cond)`.
        if matches!(m, Message::Move { x, .. } if *x > 0) {
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_groups_boundaries() {
        use AgeGroup::*;
        let cases = [
            (0, Infant),
            (1, Infant),
            (2, Child),
            (12, Child),
            (13, Teen),
            (19, Teen),
            (20, Adult),
            (64, Adult),
            (65, Senior),
            (u32::MAX, Senior),
        ];
        for (age, want) in cases {
            assert_eq!(age_group(age), want, "age {age}");
        }
    }

    #[test]
    fn http_classes() {
        assert_eq!(http_class(100), "informational");
        assert_eq!(http_class(200), "success");
        assert_eq!(http_class(204), "success");
        assert_eq!(http_class(301), "redirection");
        assert_eq!(http_class(404), "client error");
        assert_eq!(http_class(599), "server error");
        assert_eq!(http_class(99), "invalid");
        assert_eq!(http_class(600), "invalid");
        assert_eq!(http_class(0), "invalid");
    }

    #[test]
    fn classify_chars() {
        assert_eq!(classify('a'), CharKind::Vowel('a'));
        assert_eq!(classify('E'), CharKind::Vowel('e'));
        assert_eq!(classify('z'), CharKind::Consonant('z'));
        assert_eq!(classify('Q'), CharKind::Consonant('q'));
        assert_eq!(classify('0'), CharKind::Digit(0));
        assert_eq!(classify('7'), CharKind::Digit(7));
        assert_eq!(classify(' '), CharKind::Whitespace);
        assert_eq!(classify('\n'), CharKind::Whitespace);
        assert_eq!(classify('\u{3000}'), CharKind::Whitespace, "ideographic space");
        assert_eq!(classify('é'), CharKind::Other);
        assert_eq!(classify('!'), CharKind::Other);
    }

    #[test]
    fn quadrants() {
        assert_eq!(quadrant((0, 0)), "origin");
        assert_eq!(quadrant((5, 0)), "x-axis");
        assert_eq!(quadrant((-5, 0)), "x-axis");
        assert_eq!(quadrant((0, -3)), "y-axis");
        assert_eq!(quadrant((1, 1)), "I");
        assert_eq!(quadrant((-1, 1)), "II");
        assert_eq!(quadrant((-1, -1)), "III");
        assert_eq!(quadrant((1, -1)), "IV");
        assert_eq!(quadrant((i32::MIN, i32::MAX)), "II");
    }

    #[test]
    fn weekend() {
        assert!(is_weekend(Weekday::Sat));
        assert!(is_weekend(Weekday::Sun));
        for d in [Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri] {
            assert!(!is_weekend(d));
        }
    }

    #[test]
    fn describe_moves() {
        assert_eq!(describe(&Message::Quit), "quit");
        assert_eq!(describe(&Message::Move { x: 0, y: 0 }), "stay");
        assert_eq!(describe(&Message::Move { x: -3, y: 0 }), "horizontal -3");
        assert_eq!(describe(&Message::Move { x: 0, y: 9 }), "vertical 9");
        assert_eq!(describe(&Message::Move { x: 1, y: 2 }), "diagonal 1,2");
    }

    #[test]
    fn describe_writes() {
        assert_eq!(describe(&Message::Write(String::new())), "empty write");
        assert_eq!(describe(&Message::Write("héllo".into())), "write 6 bytes");
    }

    #[test]
    fn describe_colors() {
        use Color::*;
        assert_eq!(describe(&Message::ChangeColor(Rgb(0, 0, 0))), "black");
        assert_eq!(describe(&Message::ChangeColor(Rgb(7, 7, 7))), "gray 7");
        assert_eq!(describe(&Message::ChangeColor(Rgb(1, 2, 3))), "rgb 1 2 3");
        assert_eq!(
            describe(&Message::ChangeColor(Hsv { h: 30, s: 1, v: 2 })),
            "warm hue 30"
        );
        assert_eq!(
            describe(&Message::ChangeColor(Hsv { h: 200, s: 1, v: 2 })),
            "hsv 200 1 2"
        );
    }

    #[test]
    fn rightward() {
        let msgs = [
            Message::Move { x: 1, y: 0 },
            Message::Move { x: -1, y: 0 },
            Message::Quit,
            Message::Move { x: 5, y: 5 },
            Message::Move { x: 0, y: 5 },
        ];
        assert_eq!(count_rightward(&msgs), 2);
        assert_eq!(count_rightward(&[]), 0);
    }
}
