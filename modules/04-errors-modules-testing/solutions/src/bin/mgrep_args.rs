//! `mgrep_args` — a second crate target in this package: a *binary* that links
//! against the library crate (`m04_solutions`) like any external user would.
//!
//! It only parses its arguments and prints what it understood; the
//! `tests/cli_integration.rs` tests run it as a subprocess and check its exit
//! code and stderr.
//!
//! Try it:
//! ```text
//! cargo run -q -p m04-solutions --bin mgrep_args_solution -- -in --color=never foo a.txt
//! cargo run -q -p m04-solutions --bin mgrep_args_solution -- --colour=never foo; echo "exit: $?"
//! ```
//!
//! "Thin main, fat lib": all logic lives in the library, where it is unit- and
//! integration-testable; `main` only wires stdin/stdout/stderr and exit codes.

use std::error::Error;
use std::process::ExitCode;

use m04_solutions::ex15_cli_parser::{Command, USAGE, parse_args};

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Command::Run(args)) => {
            println!("{args:#?}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            // Walk the cause chain so the user sees *why* a value was rejected.
            let mut source = e.source();
            while let Some(cause) = source {
                eprintln!("  caused by: {cause}");
                source = cause.source();
            }
            eprintln!("\nFor more information, try '--help'.");
            ExitCode::from(e.exit_code())
        }
    }
}
