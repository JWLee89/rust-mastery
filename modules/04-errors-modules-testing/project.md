# Module 04 Project — `envcheck`: a configuration linter CLI

Build, by hand and with std only, a command-line tool that validates application config files
against a schema and reports **every** problem with file, line, and a fix hint, the way
`rustc` reports compile errors. The project exercises everything in this module: layered error
types with `source()` chains, a library/binary split, a deliberate module tree with a small
public API, features, profiles, and a test suite with unit, integration, and doc tests.

Estimated effort: 8–12 hours over the module's 7 days (milestones map to days 4–7). Create it
**outside** this repo's workspace (`cargo new --lib envcheck` in your own projects folder), or as
a new workspace of your own.

---

## What it does

```text
$ envcheck --schema app.schema app.conf staging.conf
app.conf:4: error: invalid value "80800" for 'server.port': number too large to fit in target type
  hint: expected an integer in 1..=65535
app.conf:9: error: unknown key 'server.colour' (did you mean 'server.color'?)
staging.conf: error: missing required key 'database.url'
error: 3 problems in 2 files
$ echo $?
1
```

Two input formats, both line-oriented (reuse your ex09 knowledge, but write it fresh):

**Config files** (INI-like): `[section]` headers, `key = value`, `#`/`;` comments, optional
double quotes around values.

**Schema file**: one rule per line, `section.key : type [required] [default=...]`:

```text
# app.schema
server.host     : string  required
server.port     : port    required
server.workers  : int(1..=64)  default=4
server.color    : enum(always|never|auto)  default=auto
database.url    : string  required
database.pool   : int(1..=1000)
log.level       : enum(error|warn|info|debug|trace) default=info
```

Supported types: `string`, `bool` (`true`/`false`), `int(lo..=hi)`, `port` (1..=65535),
`enum(a|b|c)`, `duration` (`1h30m15s`, reusing your ex13 spec).

---

## Requirements

### Functional

1. `envcheck --schema FILE CONFIG...` validates each config file and reports all problems,
   not just the first. Exit codes: `0` when everything is valid, `1` when problems were found,
   `2` for a usage error (bad CLI arguments), `3` when the schema itself is invalid.
2. Problems to detect: syntax errors (with line), duplicate keys (both lines), unknown keys
   (with a "did you mean" suggestion for edit distance <= 2 within the same section), missing
   required keys, values that don't match their type (with the underlying parse error as the
   *source*, and a type-specific hint).
3. `--format=human|short` where `short` prints one line per problem as
   `file:line: message` for editor integration.
4. `--print-effective` prints the fully resolved config (defaults filled in, sorted) instead of
   validating silently.
5. `-q/--quiet` prints only the summary line; `-h/--help` prints usage.

### Error design (the point of the project)

* **Library crate** (`src/lib.rs`): precise error types, no printing, no `std::process::exit`.
  * `SchemaError` (schema parse failures, with line).
  * `ConfigSyntaxError` (with line and kind).
  * `Problem` (a *validation finding*, not a Rust error: it's data you collect in a `Vec`). Each
    `Problem` has `file`, optional `line`, a `kind` enum, a `message()`, and an optional
    `hint()`.
  * `LoadError` wrapping `io::Error` *with the path*, exposed via `source()`.
* **Binary crate** (`src/main.rs`, thin): parses args, calls the library, prints reports, and
  maps outcomes to exit codes. It uses a std-only `Report`-style type (like ex16) for fatal
  errors, printing the cause chain.
* No `unwrap()`/`expect()` in non-test library code, enforced with
  `#![deny(clippy::unwrap_used, clippy::expect_used)]` in `lib.rs` (tests may use
  `#[allow]` or `#[expect]`).
* Every public fallible function has a `# Errors` doc section. Every error type implements
  `Error + Send + Sync + 'static`, which a test asserts.
* `size_of::<Result<(), LoadError>>()` is at most 16 bytes, which a test asserts. Box
  whatever you need to.

### Module structure

The public API should be small. Suggested tree (private modules, curated re-exports):

```text
src/
├── lib.rs            // pub use of the API: Schema, Config, validate, Problem, ProblemKind, errors
├── main.rs           // thin binary: `mod cli;` lives HERE, not in lib.rs (see note below)
├── cli.rs            // binary-only module: parse args -> Result<Command, UsageError>
├── schema.rs         // Schema, Rule, ValueType, SchemaError
├── schema/
│   └── types.rs      // ValueType::check(&str) -> Result<(), TypeMismatch>
├── config.rs         // Config parsing, ConfigSyntaxError
├── validate.rs       // validate(&Schema, &Config) -> Vec<Problem>
├── suggest.rs        // levenshtein, closest_match (pub(crate))
└── report.rs         // human/short renderers; writes to impl io::Write (pub API, or binary-only)
```

Remember that `src/main.rs` and `src/lib.rs` are **two crates**. The binary sees only the library's
`pub` API, so anything the binary calls (rendering, for example) must be `pub` in the library. A
`pub(crate)` item in `lib.rs` is invisible to `main.rs`. `cli.rs` belongs to the binary: declare it
with `mod cli;` in `main.rs` and never in `lib.rs`, and then `pub(crate)` inside it means "the binary
crate". If sharing `src/` between both roots feels confusing, move the binary to
`src/bin/envcheck/main.rs` with `cli.rs` next to it.

Use at least one each of: `pub(crate)`, `pub(super)`, a private field with a validating
constructor, and a `prelude` module.

### Crate features and profiles

* A Cargo feature `duration` (on by default) gates the `duration` type. With
  `--no-default-features`, a schema using `duration` produces a `SchemaError` saying the feature
  is disabled. Both configurations must build and pass tests.
* A custom profile `dist` (`inherits = "release"`, `lto = "fat"`, `codegen-units = 1`,
  `panic = "abort"`, `strip = true`). Compare binary sizes of `release` and `dist` (`ls -l`) and
  write the numbers in your README.

---

## Milestones

### M1 — Schema and config parsing (day 4, about 3h)

* `Schema::parse(&str) -> Result<Schema, SchemaError>` and `Config::parse(&str)`, with all
  syntax errors line-numbered.
* Unit tests for every `SchemaError` and `ConfigSyntaxError` variant (table-driven).
* Doc test on `Schema::parse` with a hidden `main` returning `Result`.

**Done when:** `cargo test` passes and `cargo clippy --all-targets -- -D warnings` is clean.

### M2 — Validation engine (day 5, about 3h)

* `ValueType::check` for all types, with the source parse error kept (e.g. `ParseIntError`
  inside `TypeMismatch`).
* `validate(&schema, &config) -> Vec<Problem>`: unknown keys with suggestions, missing required
  keys, type mismatches, defaults applied for `--print-effective`.
* A test asserting that problems come out in a deterministic order (by file, line, key).

**Done when:** a single config with five different problems yields five `Problem`s with
correct lines and hints.

### M3 — The binary (day 6, about 2–3h)

* Hand-written argument parsing with rich `UsageError`s (unknown option with suggestion,
  missing value, bad `--format` choice), exit code 2.
* Human and short renderers writing to `&mut impl io::Write`, so they're unit-testable with a
  `Vec<u8>`.
* Fatal errors (unreadable file, invalid schema) printed with their full `source()` chain.

**Done when:** you can reproduce the transcript at the top of this file.

### M4 — Integration tests and polish (day 7, about 2–3h)

* `tests/fixtures/` with valid and invalid schemas and configs.
* `tests/cli.rs` runs the real binary via `env!("CARGO_BIN_EXE_envcheck")` and asserts on
  exit codes 0/1/2/3, stdout vs stderr, and exact output for one golden case.
* `tests/common/mod.rs` with a `TempDir`-like RAII helper (std only) for tests that write files.
* `cargo doc --open` shows a crate-level `//!` overview with a runnable example, and has no
  broken intra-doc links.
* Feature matrix: `cargo test` and `cargo test --no-default-features` both pass.

---

## Acceptance criteria

- [ ] `cargo test` (unit + integration + doc tests) passes; `cargo test --no-default-features` passes.
- [ ] `cargo clippy --all-targets -- -D warnings` is clean; `lib.rs` denies `unwrap_used`/`expect_used`.
- [ ] Exit codes exactly as specified (0/1/2/3), covered by integration tests.
- [ ] Every error type is `Error + Send + Sync + 'static`; wrapping errors expose causes via
      `source()` and do not repeat the cause's message in `Display`.
- [ ] Reports include file, line (when applicable), message, and hint; all problems in all files
      are reported in one run.
- [ ] Public API: `lib.rs` re-exports at most ~10 items; all modules except `prelude` are private.
- [ ] At least one doc test uses `?`, one uses `should_panic` or `compile_fail`.
- [ ] Your README lists `release` vs `dist` binary sizes.

---

## Stretch goals

1. **Mutation check:** install `cargo-mutants` and run it on the library. Kill every surviving
   mutant in `validate.rs` and `schema/types.rs` by adding tests. Record before/after counts.
2. **Property tests:** add `proptest` as a dev-dependency and test that
   `Config::parse(render(cfg)) == cfg` for generated configs, and that `levenshtein` is
   symmetric and satisfies the triangle inequality.
3. **Workspace split:** turn the project into a workspace with `envcheck-core` (library) and
   `envcheck` (binary), sharing `[workspace.package]`, `[workspace.dependencies]`, and
   `[workspace.lints]`.
4. **Column numbers and carets:** report `file:line:col` and print the offending line with a
   `^^^^` underline under the bad value, rustc-style.
5. **Compare with the ecosystem:** on a branch, replace your hand-written error boilerplate
   with `thiserror` (library) and `anyhow` (binary), and your CLI parser with `clap` derive.
   Diff the line counts and binary sizes, and write down what you'd choose for a real
   project and why.
6. **Benchmark:** generate a 100k-line config and measure parse and validate time with
   `std::time::Instant` in a `--release` build (Module 13 does this properly). Find and remove
   one unnecessary allocation per line.
