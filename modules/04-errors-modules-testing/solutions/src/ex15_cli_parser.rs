//! # ex15 — A mini CLI argument parser with rich errors (★★★★)
//!
//! **Goal:** hand-write the argument parser for a `grep`-like tool, the way
//! `clap` would behave, with errors precise enough that a user immediately
//! knows how to fix their command line — including "did you mean ...?"
//! suggestions. The binary `src/bin/mgrep_args.rs` and the integration tests in
//! `tests/cli_integration.rs` use this module through the public API only.
//!
//! ```text
//! mgrep [OPTIONS] PATTERN [FILE...]
//!
//!   -i, --ignore-case        case-insensitive matching
//!   -n, --line-number        prefix matches with line numbers
//!   -c, --count              print only a count of matches
//!   -m, --max-count <NUM>    stop after NUM matches
//!       --color <WHEN>       always | never | auto   (default: auto)
//!   -h, --help               print help
//! ```
//!
//! **Rules** (process arguments left to right; `args` excludes the program name):
//! 1. `--` ends option parsing: everything after it is positional. A lone `-`
//!    is positional (it conventionally means stdin).
//! 2. `-h`/`--help` returns `Command::Help` immediately (later arguments are
//!    not inspected; errors in *earlier* arguments are still reported).
//! 3. Long options: `--name` or `--name=value`. Value-taking options
//!    (`--max-count`, `--color`) take the inline value, otherwise the *next*
//!    argument, whatever it looks like (`--max-count -1` -> value `"-1"`).
//!    No next argument -> `MissingValue`. A boolean long option with `=value`
//!    -> `UnexpectedValue`. Unknown -> `UnknownOption` with a suggestion.
//! 4. Short clusters: `-inc` = `-i -n -c`. `-m` takes the rest of the cluster
//!    as its value if non-empty (`-m5`, `-im5`), else the next argument.
//!    Unknown short letter `x` -> `UnknownOption { option: "-x", suggestion: None }`.
//! 5. The first positional is the PATTERN; the rest are files. None ->
//!    `MissingPattern` (checked after all arguments are processed).
//! 6. After parsing: `--count` together with `--line-number` -> `Conflict`.
//! 7. Option names in errors are spelled as the user typed them (`-m` vs
//!    `--max-count`); conflicts always use the long names.
//!
//! **Suggestions:** for an unknown *long* option, suggest the known long option
//! with the smallest Levenshtein distance, if that distance is <= 2 (ties: the
//! first in [`LONG_OPTIONS`] order). Compare the part before any `=`.
//!
//! **Display messages** (exact):
//! * `unknown option '{option}'` + ` (did you mean '{s}'?)` when suggested
//! * `option '{option}' requires a value`
//! * `option '{option}' does not take a value`
//! * `invalid value '{value}' for '{option}': expected a non-negative integer` (source: ParseIntError)
//! * `invalid value '{value}' for '{option}': expected one of always, never, auto`
//! * `missing required argument PATTERN`
//! * `options '{a}' and '{b}' cannot be used together`
//!
//! **Hints:**
//! 1. Turn the input into an iterator *once* (`into_iter().map(Into::into)`),
//!    so "take the next argument as a value" is just `iter.next()`.
//! 2. Split the work: `parse_long(name, inline, iter, &mut opts)` and
//!    `parse_short(cluster, iter, &mut opts)`; both return `Result<Flow, CliError>`
//!    or similar, so `?` does the plumbing.
//! 3. Levenshtein with two rows of `usize` is ~15 lines.
//!
//! **Run:** `cargo test -p m04-exercises ex15` and
//! `cargo test -p m04-exercises --test cli_integration`

use std::error::Error;
use std::fmt;
use std::num::ParseIntError;
use std::path::PathBuf;

/// Help text printed for `-h`/`--help`.
pub const USAGE: &str = "\
Usage: mgrep [OPTIONS] PATTERN [FILE...]

Options:
  -i, --ignore-case        case-insensitive matching
  -n, --line-number        prefix matches with line numbers
  -c, --count              print only a count of matches
  -m, --max-count <NUM>    stop after NUM matches
      --color <WHEN>       always | never | auto (default: auto)
  -h, --help               print help
";

/// All long options, in suggestion tie-break order.
pub const LONG_OPTIONS: &[&str] = &[
    "--ignore-case",
    "--line-number",
    "--count",
    "--max-count",
    "--color",
    "--help",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Color {
    Always,
    Never,
    #[default]
    Auto,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Args {
    pub pattern: String,
    pub files: Vec<PathBuf>,
    pub ignore_case: bool,
    pub line_number: bool,
    pub count: bool,
    pub max_count: Option<usize>,
    pub color: Color,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Help,
    Run(Args),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    UnknownOption {
        option: String,
        suggestion: Option<&'static str>,
    },
    MissingValue {
        option: String,
    },
    UnexpectedValue {
        option: String,
    },
    InvalidNumber {
        option: String,
        value: String,
        source: ParseIntError,
    },
    InvalidChoice {
        option: String,
        value: String,
    },
    MissingPattern,
    Conflict {
        a: &'static str,
        b: &'static str,
    },
}

impl CliError {
    /// Process exit code for this error. By convention (`sysexits.h`
    /// `EX_USAGE` is 64, but GNU tools and clap use 2) usage errors exit with 2.
    pub fn exit_code(&self) -> u8 {
        2
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::UnknownOption { option, suggestion } => {
                write!(f, "unknown option '{option}'")?;
                if let Some(s) = suggestion {
                    write!(f, " (did you mean '{s}'?)")?;
                }
                Ok(())
            }
            CliError::MissingValue { option } => write!(f, "option '{option}' requires a value"),
            CliError::UnexpectedValue { option } => {
                write!(f, "option '{option}' does not take a value")
            }
            CliError::InvalidNumber { option, value, .. } => write!(
                f,
                "invalid value '{value}' for '{option}': expected a non-negative integer"
            ),
            CliError::InvalidChoice { option, value } => write!(
                f,
                "invalid value '{value}' for '{option}': expected one of always, never, auto"
            ),
            CliError::MissingPattern => f.write_str("missing required argument PATTERN"),
            CliError::Conflict { a, b } => {
                write!(f, "options '{a}' and '{b}' cannot be used together")
            }
        }
    }
}

impl Error for CliError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            CliError::InvalidNumber { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Whether parsing should continue or stop early with `--help`.
enum Flow {
    Continue,
    Help,
}

/// Parse command-line arguments (excluding the program name).
///
/// # Errors
/// The first [`CliError`] encountered; see the module docs for the rules.
pub fn parse_args<I, S>(args: I) -> Result<Command, CliError>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    // Generic over the item type so callers can pass `std::env::args()`
    // (Strings), a `&[&str]` in tests, or a Vec<String> — no conversion
    // boilerplate at call sites.
    let mut iter = args.into_iter().map(Into::into);
    let mut opts = Args::default();
    let mut positionals: Vec<String> = Vec::new();

    while let Some(arg) = iter.next() {
        let flow = if arg == "--" {
            // `by_ref` would also work; `extend` consumes the rest directly.
            positionals.extend(iter.by_ref());
            Flow::Continue
        } else if let Some(long) = arg.strip_prefix("--") {
            let (name, inline) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v)),
                None => (long, None),
            };
            parse_long(name, inline, &mut iter, &mut opts)?
        } else if arg.len() > 1
            && let Some(cluster) = arg.strip_prefix('-')
        {
            parse_short(cluster, &mut iter, &mut opts)?
        } else {
            positionals.push(arg);
            Flow::Continue
        };
        if let Flow::Help = flow {
            return Ok(Command::Help);
        }
    }

    let mut positionals = positionals.into_iter();
    opts.pattern = positionals.next().ok_or(CliError::MissingPattern)?;
    opts.files = positionals.map(PathBuf::from).collect();

    if opts.count && opts.line_number {
        return Err(CliError::Conflict {
            a: "--count",
            b: "--line-number",
        });
    }
    Ok(Command::Run(opts))
}

/// Handle `--name[=inline]`.
fn parse_long(
    name: &str,
    inline: Option<&str>,
    rest: &mut impl Iterator<Item = String>,
    opts: &mut Args,
) -> Result<Flow, CliError> {
    let option = format!("--{name}");
    // Boolean options: reject `=value`.
    let flag: Option<&mut bool> = match name {
        "ignore-case" => Some(&mut opts.ignore_case),
        "line-number" => Some(&mut opts.line_number),
        "count" => Some(&mut opts.count),
        _ => None,
    };
    if let Some(flag) = flag {
        if inline.is_some() {
            return Err(CliError::UnexpectedValue { option });
        }
        *flag = true;
        return Ok(Flow::Continue);
    }
    match name {
        "help" if inline.is_some() => Err(CliError::UnexpectedValue { option }),
        "help" => Ok(Flow::Help),
        "max-count" | "color" => {
            let value = match inline {
                Some(v) => v.to_owned(),
                None => rest.next().ok_or_else(|| CliError::MissingValue {
                    option: option.clone(),
                })?,
            };
            apply_value(&option, value, opts)?;
            Ok(Flow::Continue)
        }
        _ => Err(CliError::UnknownOption {
            suggestion: suggest(&option),
            option,
        }),
    }
}

/// Handle a cluster of short options (the text after the leading `-`).
fn parse_short(
    cluster: &str,
    rest: &mut impl Iterator<Item = String>,
    opts: &mut Args,
) -> Result<Flow, CliError> {
    for (i, ch) in cluster.char_indices() {
        match ch {
            'i' => opts.ignore_case = true,
            'n' => opts.line_number = true,
            'c' => opts.count = true,
            'h' => return Ok(Flow::Help),
            'm' => {
                // The rest of the cluster (after this 1-byte 'm') is the value.
                let tail = &cluster[i + 1..];
                let value = if tail.is_empty() {
                    rest.next().ok_or_else(|| CliError::MissingValue {
                        option: "-m".into(),
                    })?
                } else {
                    tail.to_owned()
                };
                apply_value("-m", value, opts)?;
                // The value consumed the rest of the cluster.
                return Ok(Flow::Continue);
            }
            other => {
                return Err(CliError::UnknownOption {
                    option: format!("-{other}"),
                    suggestion: None,
                });
            }
        }
    }
    Ok(Flow::Continue)
}

/// Store the value of a value-taking option (`option` is as typed by the user).
fn apply_value(option: &str, value: String, opts: &mut Args) -> Result<(), CliError> {
    if option == "--color" {
        opts.color = match value.as_str() {
            "always" => Color::Always,
            "never" => Color::Never,
            "auto" => Color::Auto,
            _ => {
                return Err(CliError::InvalidChoice {
                    option: option.to_owned(),
                    value,
                });
            }
        };
    } else {
        // `-m` / `--max-count`
        match value.parse::<usize>() {
            Ok(n) => opts.max_count = Some(n),
            Err(source) => {
                return Err(CliError::InvalidNumber {
                    option: option.to_owned(),
                    value,
                    source,
                });
            }
        }
    }
    Ok(())
}

/// The closest known long option within edit distance 2, if any.
pub fn suggest(unknown: &str) -> Option<&'static str> {
    LONG_OPTIONS
        .iter()
        .map(|&known| (levenshtein(unknown, known), known))
        .filter(|&(d, _)| d <= 2)
        // `min_by_key` returns the *first* minimum, which gives the
        // documented tie-break order for free.
        .min_by_key(|&(d, _)| d)
        .map(|(_, known)| known)
}

/// Classic dynamic-programming edit distance over `char`s, O(n*m) time and
/// O(m) space (two rows).
pub fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.chars().enumerate() {
        cur[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let substitution = prev[j] + usize::from(ca != cb);
            cur[j + 1] = substitution.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

// Alternative approaches:
// * Real projects use `clap` (derive API) or `lexopt`/`pico-args` for tiny
//   binaries. `lexopt` is close to this design: a pull-based lexer over args
//   that yields `Short('m')`, `Long("color")`, `Value(..)`.
// * Arguments are not guaranteed to be UTF-8 on Unix. Production parsers take
//   `std::env::args_os()` (`OsString`) and only convert where needed;
//   `std::env::args()` panics on non-UTF-8 arguments.

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Args {
        match parse_args(args.iter().copied()) {
            Ok(Command::Run(a)) => a,
            other => panic!("expected Run, got {other:?}"),
        }
    }

    fn err(args: &[&str]) -> CliError {
        parse_args(args.iter().copied()).expect_err("expected an error")
    }

    #[test]
    fn pattern_and_files() {
        let a = run(&["foo", "a.txt", "b.txt"]);
        assert_eq!(a.pattern, "foo");
        assert_eq!(
            a.files,
            vec![PathBuf::from("a.txt"), PathBuf::from("b.txt")]
        );
        assert!(!a.ignore_case && !a.line_number && !a.count);
        assert_eq!(a.max_count, None);
        assert_eq!(a.color, Color::Auto);
    }

    #[test]
    fn long_and_short_booleans() {
        let a = run(&["--ignore-case", "-n", "pat"]);
        assert!(a.ignore_case && a.line_number && !a.count);
        let a = run(&["pat", "-c"]);
        assert!(a.count, "options may follow positionals");
    }

    #[test]
    fn short_clusters() {
        let a = run(&["-in", "pat"]);
        assert!(a.ignore_case && a.line_number);
        let a = run(&["-icm7", "pat"]);
        assert!(a.ignore_case && a.count);
        assert_eq!(a.max_count, Some(7));
    }

    #[test]
    fn max_count_forms() {
        assert_eq!(run(&["-m", "3", "p"]).max_count, Some(3));
        assert_eq!(run(&["-m3", "p"]).max_count, Some(3));
        assert_eq!(run(&["--max-count", "0", "p"]).max_count, Some(0));
        assert_eq!(run(&["--max-count=12", "p"]).max_count, Some(12));
        assert_eq!(
            run(&["-m1", "-m2", "p"]).max_count,
            Some(2),
            "last one wins"
        );
    }

    #[test]
    fn color_values() {
        assert_eq!(run(&["--color=always", "p"]).color, Color::Always);
        assert_eq!(run(&["--color", "never", "p"]).color, Color::Never);
        assert_eq!(run(&["--color=auto", "p"]).color, Color::Auto);
    }

    #[test]
    fn double_dash_and_lone_dash() {
        let a = run(&["-i", "--", "-n", "--count"]);
        assert!(a.ignore_case && !a.line_number && !a.count);
        assert_eq!(a.pattern, "-n");
        assert_eq!(a.files, vec![PathBuf::from("--count")]);
        let a = run(&["pat", "-"]);
        assert_eq!(a.files, vec![PathBuf::from("-")]);
    }

    #[test]
    fn help_wins_and_stops() {
        assert_eq!(parse_args(["-h"]), Ok(Command::Help));
        assert_eq!(parse_args(["--help"]), Ok(Command::Help));
        assert_eq!(parse_args(["-ih"]), Ok(Command::Help));
        // later garbage is not inspected
        assert_eq!(parse_args(["--help", "--bogus"]), Ok(Command::Help));
        // earlier errors are still reported
        assert!(matches!(
            parse_args(["--bogus", "--help"]),
            Err(CliError::UnknownOption { .. })
        ));
    }

    #[test]
    fn accepts_owned_strings() {
        let v: Vec<String> = vec!["-c".into(), "x".into()];
        assert!(matches!(parse_args(v), Ok(Command::Run(a)) if a.count));
    }

    #[test]
    fn missing_pattern() {
        assert_eq!(err(&[]), CliError::MissingPattern);
        assert_eq!(err(&["-i"]), CliError::MissingPattern);
        assert_eq!(
            CliError::MissingPattern.to_string(),
            "missing required argument PATTERN"
        );
    }

    #[test]
    fn missing_values() {
        let e = err(&["pat", "-m"]);
        assert_eq!(
            e,
            CliError::MissingValue {
                option: "-m".into()
            }
        );
        assert_eq!(e.to_string(), "option '-m' requires a value");
        assert_eq!(
            err(&["pat", "--color"]),
            CliError::MissingValue {
                option: "--color".into()
            }
        );
    }

    #[test]
    fn value_is_taken_even_if_it_looks_like_an_option() {
        let e = err(&["--max-count", "-1", "pat"]);
        assert!(matches!(&e, CliError::InvalidNumber { option, value, .. }
            if option == "--max-count" && value == "-1"));
    }

    #[test]
    fn invalid_number_has_source() {
        let e = err(&["-mten", "pat"]);
        assert_eq!(
            e.to_string(),
            "invalid value 'ten' for '-m': expected a non-negative integer"
        );
        assert_eq!(
            e.source().unwrap().to_string(),
            "invalid digit found in string"
        );
    }

    #[test]
    fn invalid_choice() {
        let e = err(&["--color=sometimes", "pat"]);
        assert_eq!(
            e,
            CliError::InvalidChoice {
                option: "--color".into(),
                value: "sometimes".into()
            }
        );
        assert_eq!(
            e.to_string(),
            "invalid value 'sometimes' for '--color': expected one of always, never, auto"
        );
        assert!(e.source().is_none());
    }

    #[test]
    fn unexpected_value_for_boolean() {
        let e = err(&["--count=3", "pat"]);
        assert_eq!(
            e,
            CliError::UnexpectedValue {
                option: "--count".into()
            }
        );
        assert_eq!(e.to_string(), "option '--count' does not take a value");
        assert_eq!(
            err(&["--help=yes"]),
            CliError::UnexpectedValue {
                option: "--help".into()
            }
        );
    }

    #[test]
    fn unknown_short() {
        let e = err(&["-ix", "pat"]);
        assert_eq!(
            e,
            CliError::UnknownOption {
                option: "-x".into(),
                suggestion: None
            }
        );
        assert_eq!(e.to_string(), "unknown option '-x'");
    }

    #[test]
    fn unknown_long_with_suggestion() {
        let e = err(&["--colour=never", "pat"]);
        assert_eq!(
            e,
            CliError::UnknownOption {
                option: "--colour".into(),
                suggestion: Some("--color")
            }
        );
        assert_eq!(
            e.to_string(),
            "unknown option '--colour' (did you mean '--color'?)"
        );
        assert_eq!(
            err(&["--ignorecase", "pat"]),
            CliError::UnknownOption {
                option: "--ignorecase".into(),
                suggestion: Some("--ignore-case")
            }
        );
        assert_eq!(
            err(&["--frobnicate", "pat"]),
            CliError::UnknownOption {
                option: "--frobnicate".into(),
                suggestion: None
            }
        );
    }

    #[test]
    fn conflict_uses_long_names() {
        let e = err(&["-cn", "pat"]);
        assert_eq!(
            e,
            CliError::Conflict {
                a: "--count",
                b: "--line-number"
            }
        );
        assert_eq!(
            e.to_string(),
            "options '--count' and '--line-number' cannot be used together"
        );
    }

    #[test]
    fn exit_code_is_two() {
        assert_eq!(err(&[]).exit_code(), 2);
    }

    #[test]
    fn levenshtein_basics() {
        assert_eq!(levenshtein("", ""), 0);
        assert_eq!(levenshtein("abc", ""), 3);
        assert_eq!(levenshtein("", "ab"), 2);
        assert_eq!(levenshtein("kitten", "sitting"), 3);
        assert_eq!(levenshtein("--colour", "--color"), 1);
        assert_eq!(levenshtein("héllo", "hello"), 1, "counts chars, not bytes");
    }

    #[test]
    fn suggest_ties_and_limits() {
        assert_eq!(suggest("--count"), Some("--count"));
        assert_eq!(suggest("--cont"), Some("--count"));
        assert_eq!(suggest("--max"), None);
        assert_eq!(suggest("--hel"), Some("--help"));
    }
}
