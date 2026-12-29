//! # Exercise 05 — Parse text commands into an enum (★★)
//!
//! **Goal:** turn untrusted lines of text into a strongly typed `Command`, or a
//! precise `ParseError`. After parsing, the rest of a program never has to look
//! at strings again ("parse, don't validate").
//!
//! **Grammar** (words separated by any whitespace; the command word is
//! case-insensitive; arguments are case-sensitive):
//!
//! | input                     | result                                          |
//! |---------------------------|-------------------------------------------------|
//! | `quit` / `exit` / `q`     | `Quit` (no arguments allowed)                   |
//! | `move <dx> <dy>`          | `Move { dx, dy }` (i32s)                        |
//! | `say <word>...`           | `Say(words joined by one space)` (>= 1 word)    |
//! | `color #rrggbb`           | `Color { r, g, b }` (exactly 6 hex digits)      |
//! | `tp <x> <y> [z]`          | `Teleport { x, y, z: Option<i32> }`             |
//!
//! Errors: blank line -> `Empty`; unknown word -> `UnknownCommand(word as typed)`;
//! wrong number of args -> `WrongArity { command, expected, got }` (see tests
//! for the exact `command`/`expected` strings); bad integer ->
//! `BadNumber(token)`; bad color -> `BadColor(token)`.
//!
//! **Concepts:** enums with tuple/struct/unit variants, error enums, slice
//! patterns over `&[&str]`, or-patterns, `let`-`else`, `?` with `map_err`.
//!
//! **Hints (progressive):**
//! 1. `let words: Vec<&str> = line.split_whitespace().collect();`
//! 2. `let [cmd, args @ ..] = words.as_slice() else { return Err(ParseError::Empty) };`
//! 3. Lowercase the command word, then `match (cmd.as_str(), args) { ("move", [dx, dy]) => ... }`.
//! 4. Write a helper `fn int(tok: &str) -> Result<i32, ParseError>`.
//! 5. Hex: check `len() == 6` and `bytes().all(|b| b.is_ascii_hexdigit())`
//!    *before* `u8::from_str_radix` (which would accept a leading `+`!).
//!
//! **Run:** `cargo test -p m03-exercises ex05`

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Quit,
    Move { dx: i32, dy: i32 },
    Say(String),
    Color { r: u8, g: u8, b: u8 },
    Teleport { x: i32, y: i32, z: Option<i32> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    UnknownCommand(String),
    WrongArity {
        command: &'static str,
        expected: &'static str,
        got: usize,
    },
    BadNumber(String),
    BadColor(String),
}

pub fn parse(line: &str) -> Result<Command, ParseError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_blank() {
        assert_eq!(parse(""), Err(ParseError::Empty));
        assert_eq!(parse("   \t  "), Err(ParseError::Empty));
    }

    #[test]
    fn quit_aliases_case_insensitive() {
        for s in ["quit", "exit", "q", "QUIT", "  Exit  "] {
            assert_eq!(parse(s), Ok(Command::Quit), "input {s:?}");
        }
    }

    #[test]
    fn quit_rejects_args() {
        assert_eq!(
            parse("quit now"),
            Err(ParseError::WrongArity {
                command: "quit",
                expected: "0",
                got: 1
            })
        );
    }

    #[test]
    fn move_ok_and_negative() {
        assert_eq!(parse("move 3 -4"), Ok(Command::Move { dx: 3, dy: -4 }));
        assert_eq!(parse("MOVE   0\t0"), Ok(Command::Move { dx: 0, dy: 0 }));
    }

    #[test]
    fn move_errors() {
        assert_eq!(
            parse("move 3"),
            Err(ParseError::WrongArity {
                command: "move",
                expected: "2",
                got: 1
            })
        );
        assert_eq!(
            parse("move 1 2 3"),
            Err(ParseError::WrongArity {
                command: "move",
                expected: "2",
                got: 3
            })
        );
        assert_eq!(
            parse("move 1 two"),
            Err(ParseError::BadNumber("two".into()))
        );
        assert_eq!(
            parse("move 99999999999 1"),
            Err(ParseError::BadNumber("99999999999".into()))
        );
    }

    #[test]
    fn say_joins_words_and_keeps_case() {
        assert_eq!(
            parse("say   Hello,   World! "),
            Ok(Command::Say("Hello, World!".into()))
        );
        assert_eq!(parse("Say x"), Ok(Command::Say("x".into())));
        assert_eq!(
            parse("say"),
            Err(ParseError::WrongArity {
                command: "say",
                expected: "1+",
                got: 0
            })
        );
    }

    #[test]
    fn color_ok() {
        assert_eq!(
            parse("color #ff0080"),
            Ok(Command::Color {
                r: 255,
                g: 0,
                b: 128
            })
        );
        assert_eq!(
            parse("color #A0b1C2"),
            Ok(Command::Color {
                r: 0xa0,
                g: 0xb1,
                b: 0xc2
            })
        );
    }

    #[test]
    fn color_errors() {
        for bad in ["ff0080", "#ff008", "#ff00801", "#gg0000", "#+f0000", "#ff 00"] {
            let line = format!("color {bad}");
            let res = parse(&line);
            assert!(
                matches!(res, Err(ParseError::BadColor(_)) | Err(ParseError::WrongArity { .. })),
                "{line:?} gave {res:?}"
            );
        }
        assert_eq!(
            parse("color #gg0000"),
            Err(ParseError::BadColor("#gg0000".into()))
        );
        assert_eq!(
            parse("color"),
            Err(ParseError::WrongArity {
                command: "color",
                expected: "1",
                got: 0
            })
        );
    }

    #[test]
    fn color_multibyte_is_rejected_not_panicking() {
        // 6 bytes but not 6 hex digits: "é" is 2 bytes in UTF-8.
        assert_eq!(
            parse("color #éé00"),
            Err(ParseError::BadColor("#éé00".into()))
        );
    }

    #[test]
    fn teleport_two_or_three() {
        assert_eq!(
            parse("tp 1 2"),
            Ok(Command::Teleport {
                x: 1,
                y: 2,
                z: None
            })
        );
        assert_eq!(
            parse("tp 1 2 -3"),
            Ok(Command::Teleport {
                x: 1,
                y: 2,
                z: Some(-3)
            })
        );
        assert_eq!(
            parse("tp 1"),
            Err(ParseError::WrongArity {
                command: "tp",
                expected: "2 or 3",
                got: 1
            })
        );
        assert_eq!(parse("tp 1 2 z"), Err(ParseError::BadNumber("z".into())));
    }

    #[test]
    fn unknown_keeps_original_spelling() {
        assert_eq!(
            parse("Dance now"),
            Err(ParseError::UnknownCommand("Dance".into()))
        );
    }
}
