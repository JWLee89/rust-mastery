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
    todo!()
}

/// 1xx "informational", 2xx "success", 3xx "redirection", 4xx "client error",
/// 5xx "server error", anything else "invalid".
pub fn http_class(code: u16) -> &'static str {
    todo!()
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
    todo!()
}

/// "origin", "x-axis", "y-axis", or "I"/"II"/"III"/"IV" (counter-clockwise from +x,+y).
pub fn quadrant(p: (i32, i32)) -> &'static str {
    todo!()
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
    todo!()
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
    todo!()
}

/// Count how many messages are moves going right (x > 0). Use `matches!` with a guard.
pub fn count_rightward(msgs: &[Message]) -> usize {
    todo!()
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
