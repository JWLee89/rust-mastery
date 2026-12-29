//! Integration tests for `ex15_cli_parser` and the `mgrep_args` binary.
//!
//! Two levels of testing:
//! 1. the public library API (`parse_args`), and
//! 2. the compiled binary, run as a subprocess. Cargo builds every `[[bin]]`
//!    target before running integration tests and exposes its path in the
//!    compile-time env var `CARGO_BIN_EXE_<name>`.
//!
//! Run only this file: `cargo test -p m04-solutions --test cli_integration`

use std::process::{Command as Process, Output};

use m04_solutions::ex15_cli_parser::{CliError, Color, Command, USAGE, parse_args};

fn mgrep(args: &[&str]) -> Output {
    Process::new(env!("CARGO_BIN_EXE_mgrep_args_solution"))
        .args(args)
        .output()
        .expect("failed to spawn mgrep_args")
}

#[test]
fn public_api_parses_a_realistic_command_line() {
    let cmd = parse_args(["-in", "--color=never", "-m", "5", "TODO", "src/main.rs"]).unwrap();
    let Command::Run(args) = cmd else {
        panic!("expected Run, got {cmd:?}");
    };
    assert!(args.ignore_case && args.line_number && !args.count);
    assert_eq!(args.color, Color::Never);
    assert_eq!(args.max_count, Some(5));
    assert_eq!(args.pattern, "TODO");
    assert_eq!(args.files.len(), 1);
}

#[test]
fn public_api_errors_are_matchable() {
    let err = parse_args(["--max-count"]).unwrap_err();
    assert!(matches!(err, CliError::MissingValue { ref option } if option == "--max-count"));
    assert_eq!(err.exit_code(), 2);
}

#[test]
fn binary_prints_help_and_succeeds() {
    let out = mgrep(&["--help"]);
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), USAGE);
    assert!(out.stderr.is_empty());
}

#[test]
fn binary_reports_usage_error_with_exit_code_2() {
    let out = mgrep(&["--colour=never", "foo"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.starts_with("error: unknown option '--colour' (did you mean '--color'?)"),
        "stderr was: {stderr}"
    );
    assert!(stderr.contains("try '--help'"));
    assert!(out.stdout.is_empty(), "errors go to stderr, not stdout");
}

#[test]
fn binary_prints_cause_chain() {
    let out = mgrep(&["-m", "lots", "foo"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("caused by: invalid digit found in string"),
        "stderr was: {stderr}"
    );
}

#[test]
fn binary_success_prints_parsed_args() {
    let out = mgrep(&["-c", "needle", "haystack.txt"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("pattern: \"needle\""),
        "stdout was: {stdout}"
    );
    assert!(stdout.contains("count: true"));
}
