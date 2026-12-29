# Module 14 Project: `shorty`, a production-shaped URL shortener library + CLI

**Estimated time:** 8-12 hours over the module's days 10-12 (README §8: milestones 1-2 on day 10,
3-4 on day 11, 5 on day 12), plus whatever stretch goals you choose.
**Where:** a new **workspace** outside this repo (`mkdir shorty && cd shorty`). Use std only for
the core. In the adapter and binary crates you *may* use `thiserror`, `tracing`, `proptest` and
`insta` if you have network access, but each milestone can be finished with std alone.

## Why this project

A URL shortener is small enough to finish in three days, and it has every boundary a real service
has: untrusted input (URLs, slugs), storage, time (expiry), configuration, errors that cross layers,
and a thin user-facing shell. The point is not the algorithm. The point is that **someone else could
depend on your crate**, and every design decision in this module shows up in its public API:

* newtypes that make invalid slugs and URLs unrepresentable (parse, don't validate),
* ports (`LinkRepository`, `Clock`, `SlugGenerator`) with in-memory and file adapters,
* a builder for the service configuration, `Default` + struct update for the simple parts,
* a `#[non_exhaustive]` library error enum with `source()` chains,
* iterator-returning queries, `#[must_use]`, an RAII timing guard,
* lib + thin bin, workspace lints, docs with examples, table-driven and property tests.

When you finish, run the code review checklist (README §9.1) on your own code, as if a colleague had
sent you the PR.

## Architecture (target layout)

```text
shorty/
├── Cargo.toml                 [workspace], [workspace.package], [workspace.lints]
├── rustfmt.toml
├── crates/
│   ├── shorty-core/           domain + ports. NO std::fs, NO std::time::SystemTime::now()
│   │   └── src/{lib.rs, slug.rs, target_url.rs, link.rs, ports.rs, service.rs, error.rs, config.rs}
│   ├── shorty-store-file/     ADAPTER: impl LinkRepository backed by a line-oriented file
│   └── shorty-cli/            thin binary: parse args, build adapters, wire, print, exit code
└── crates/shorty-core/tests/  integration tests using only in-memory adapters + FakeClock

dependencies point inward:

   shorty-cli ──► shorty-store-file ──► shorty-core
        └────────────────────────────────►┘
```

## Requirements

### Domain types (`shorty-core`)

1. `Slug`: 3-32 chars, `[a-z0-9-]`, not starting or ending with `-`, with no `--`. The field is
   private. Implement `FromStr`, `TryFrom<&str>`, `TryFrom<String>` (reuse the allocation when it is
   valid), `AsRef<str>`, `Display`, `as_str()`, `into_string()`. Derive `Debug, Clone, PartialEq,
   Eq, Hash, PartialOrd, Ord`. Reserved words (`api`, `admin`, `static`) are rejected.
2. `TargetUrl`: must start with `http://` or `https://`, must have a non-empty host, length at most
   2048, no ASCII whitespace or control characters. Same conversion set as `Slug`. Add `host(&self)
   -> &str` (a borrowed view, no allocation).
3. `LinkId(u64)` newtype. `Link { id, slug, target, created_at: Timestamp, expires_at:
   Option<Timestamp>, hits: u64 }`, where `Timestamp` is a newtype over seconds since the Unix
   epoch. Fields private, getters without `get_`.
4. Validation errors are typed: `SlugError` and `UrlError` are `#[non_exhaustive]` enums whose
   variants say *what* is wrong (`TooShort { len }`, `InvalidChar { ch, index }`, `Reserved`, ...).

### Ports (`shorty-core::ports`)

5. `trait LinkRepository` (dyn-compatible): `insert(&mut self, NewLink) -> Result<Link, RepoError>`,
   `by_slug(&self, &Slug) -> Result<Option<Link>, RepoError>`, `record_hit(&mut self, &Slug) ->
   Result<(), RepoError>`, `delete(&mut self, &Slug) -> Result<bool, RepoError>`, and
   `list(&self) -> Result<Vec<Link>, RepoError>`. Explain in a doc comment why `list` returns a
   `Vec` here (dyn compatibility) while the service returns `impl Iterator`.
6. `trait Clock { fn now(&self) -> Timestamp; }` and `trait SlugGenerator { fn next_slug(&mut self)
   -> Slug; }`.
7. Forwarding impls: `impl<T: LinkRepository + ?Sized> LinkRepository for Box<T>` and
   `impl<T: Clock + ?Sized> Clock for &T`.
8. In-memory adapters shipped in core behind `#[cfg(any(test, feature = "testing"))]`:
   `InMemoryRepo`, `FakeClock` (`Cell`-based, `advance(&self, secs)`), `SequenceSlugs` (yields
   `aaa`, `aab`, ...).

### Service and configuration

9. `ShortenerConfig` with `Default` (`default_ttl: None`, `max_links: 10_000`,
   `allow_custom_slugs: true`, `blocked_hosts: Vec::new()`), constructed with struct update syntax in
   tests: `ShortenerConfig { max_links: 2, ..Default::default() }`.
10. `Shortener<R, C, G>` is generic over its three ports (static dispatch), built with an **owned
    builder**: `Shortener::builder().repo(r).clock(c).slugs(g).config(cfg).build()?`.
    Missing ports are a `BuildError`, not a panic. (Stretch: make missing ports a *compile* error
    with the typestate pattern from Module 12.)
11. Operations:
    * `shorten(&mut self, url: impl AsRef<str>, custom: Option<&str>) -> Result<Link, ShortenError>`:
      parses at the boundary, rejects blocked hosts, respects `max_links` and
      `allow_custom_slugs`, and retries generated slugs on collision (at most 5 times).
    * `resolve(&mut self, slug: &str) -> Result<TargetUrl, ShortenError>`: counts the hit and
      returns `Expired` when `now >= expires_at`.
    * `links_for_host<'a>(&'a self, host: &'a str) -> Result<impl Iterator<Item = Link> + 'a,
      ShortenError>` and `top(&self, n: usize) -> Result<Vec<Link>, ShortenError>` (most hits first,
      ties by slug).
    * `purge_expired(&mut self) -> Result<usize, ShortenError>`, marked `#[must_use]` with a message.
12. `ShortenError` is `#[non_exhaustive]`, implements `Display` (lowercase, no source repeated) and
    `Error::source`, and wraps `SlugError`, `UrlError` and `RepoError` with `From` so `?` works.
    It is `Send + Sync + 'static` (assert this in a test).
13. An RAII `OpTimer` guard (`#[must_use]`) records the duration of every service operation into a
    `Metrics` value you can query (`metrics.count("shorten")`, `metrics.total("resolve")`). It
    must record even when the operation returns early with `?`.

### File adapter (`shorty-store-file`)

14. `FileRepo::open(path: impl AsRef<Path>) -> Result<FileRepo, FileRepoError>` loads a
    tab-separated file (one link per line). Writes go to a temporary file, which is then renamed
    over the original, so a crash never leaves a half-written store. Corrupt lines produce an error
    with the line number, not a panic.
15. `FileRepoError` wraps `io::Error` and keeps the path. It converts into `RepoError` (you decide
    how: `RepoError::Backend(Box<dyn Error + Send + Sync>)` is a reasonable choice).

### Binary (`shorty-cli`)

16. `main.rs` stays under ~40 lines: `fn main() -> ExitCode`, parse `std::env::args` (`shorten
    <url> [--slug s]`, `resolve <slug>`, `top [n]`, `purge`), build `FileRepo` + `SystemClock` +
    a random or sequential generator, call the library, print results to stdout and errors to
    stderr with the full `source()` chain, exit with code 2 on usage errors and 1 on failures.
17. No `unwrap`/`expect` in library crates outside tests (`clippy::unwrap_used` at warn, CI uses
    `-D warnings`).

### Quality

18. Workspace lints: `pedantic` at warn (priority -1) with justified allows, `unsafe_code =
    "forbid"`, `missing_docs = "warn"` in core. `cargo clippy --workspace --all-targets -- -D
    warnings` and `cargo fmt --check` are clean.
19. Every public item in `shorty-core` has a doc comment. `Slug`, `TargetUrl` and `Shortener` have
    `# Examples` doctests, and every fallible public fn has an `# Errors` section.
20. Tests: table-driven tests for `Slug` and `TargetUrl` parsing (at least 12 rows each, including
    Unicode and boundary lengths), integration tests of the service using only in-memory adapters
    and `FakeClock` (expiry tested without sleeping), and a property test (hand-rolled PRNG or
    `proptest`): every string that `Slug::from_str` accepts round-trips through `Display`, and every
    generated slug parses.

## Milestones

| # | Milestone | Done when |
|---|---|---|
| 1 | Workspace skeleton, lints, rustfmt, `Slug` + `TargetUrl` + errors with table-driven tests | `cargo test -p shorty-core` passes; clippy is clean; both newtypes have doctests |
| 2 | Ports, in-memory adapters, `ShortenerConfig`, builder, `shorten` + `resolve` | integration tests cover custom slugs, collisions, blocked hosts, `max_links`, expiry with `FakeClock` |
| 3 | Queries (`links_for_host`, `top`, `purge_expired`), `OpTimer` + `Metrics`, error polish | `report(&err)` prints full chains; early-return timing test passes; `Send + Sync` asserted |
| 4 | `shorty-store-file` with atomic writes and line-numbered errors | round-trip test through a temp dir; corrupt-file test names the line |
| 5 | `shorty-cli` thin binary, property test, docs pass, self-review against README §9.1 | `cargo run -p shorty-cli -- shorten https://example.com` works end to end; review notes written |

## Acceptance criteria

* `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt
  --check` and `cargo doc --no-deps -p shorty-core` (no warnings) all succeed.
* `shorty-core` has **no** dependency on `std::fs`, `std::env` or the system clock. Check it with
  `grep -rn "std::fs\|SystemTime::now\|std::env" crates/shorty-core/src` (expect no output).
* No public function takes `&String`, `&Vec<T>`, `bool` flags, or a `String` it only reads.
* No public struct has public fields whose invariants could be broken (`Slug`, `TargetUrl`, `Link`).
* `Rc<RefCell<..>>` appears nowhere. `Cell` appears only in `FakeClock` (and you can explain why).
* Every `#[allow]`/`#[expect]` has a `reason`.
* A failing `resolve` on an expired link prints, from the CLI, something like
  `error: link `abc` expired at 1767225600` with exit code 1. A malformed URL prints
  `error: invalid url: missing scheme (expected http:// or https://)` with the cause chain.
* You wrote a short `DESIGN.md` (half a page) answering: why generics rather than `dyn` for the
  service ports, which errors are `#[non_exhaustive]` and why, and what would be a semver-breaking
  change to your public API.

## Stretch goals

1. **Typestate builder:** `Shortener::builder()` returns `Builder<NoRepo, NoClock, NoSlugs>`, and
   `build()` exists only on `Builder<HasRepo, HasClock, HasSlugs>` (Module 12).
2. **`dyn` variant:** add `type DynShortener = Shortener<Box<dyn LinkRepository>, Box<dyn Clock>,
   Box<dyn SlugGenerator>>` chosen at runtime from a `--store memory|file` flag. Benchmark
   `resolve` for both variants with `std::time::Instant` over 1M calls in release mode and explain
   the difference (or the lack of one) using Module 13.
3. **Snapshot tests** with `insta` for CLI output and error messages; **fuzzing** with `cargo-fuzz`
   for `Slug::from_str`, `TargetUrl::from_str` and the file adapter's line parser (nightly).
4. **Tracing:** instrument service operations with `#[tracing::instrument(skip(self))]`, install a
   subscriber only in `shorty-cli`, and never log the full target URL at `info` level (it may
   contain tokens). Log the host instead.
5. **Semver check:** tag `0.1.0`, make one change you believe is minor (add an error variant, add a
   config field) and one you believe is major, and verify your reasoning with `cargo-semver-checks`.
6. **Thread-safe service:** wrap the service for concurrent use (`Arc<Mutex<Shortener<..>>>` or a
   repository with internal `RwLock`), argue which layer should own the locking, and write a
   multi-threaded stress test (Module 09).
