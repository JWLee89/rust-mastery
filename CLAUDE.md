# rust-mastery: notes for Claude sessions

Self-study Rust curriculum: 16 modules (modules/NN-*/ with README, drills.md, project.md, exercises/ + solutions/ crates), projects/ (33 std-only specs, each verified by building a spike), design/ (23 docs on idiomatic design and patterns), kata/ (the learner's own scratch crate). Read CONVENTIONS.md before authoring.

## State (complete, pushed)
Curriculum, projects/, design/, PDF build script, MIT license. Nothing required is pending.

## Rules that cost tokens to rediscover
* Rust 1.101, edition 2024. `gen` is a reserved word (broke a suggested `pub mod gen;`). Exercises and projects are std-only.
* The PDF is NOT committed (gitignored, ~66 MB). Build with `scripts/build_pdf.sh` (pandoc + Chrome + python3; instructions in README). It includes modules, projects/ and design/. Verify PDF text through `build/combined.md`; `pdftotext` is not installed.
* Advent of Code mentions were removed on purpose. Check with `git grep -niE 'aoc|advent' | grep -vi adventure` (macOS grep has no `\b`). "text adventure" in crab-quest is fine.
* The learner's own uncommitted work (tconv/, root Cargo.toml/Cargo.lock edits) and `git stash@{0}` (kata) must never be committed or touched unless asked. Always `git add` specific paths, never `-A`.
* History was rewritten once (PDF removed from all commits) and force-pushed with the user's approval. Otherwise never force-push.
* Verify specs by building throwaway spikes in /tmp, not in the repo. Miri: `cargo +nightly-2025-03-07 miri test`.
* Token-saving: one agent per task, commit+push after each file, avoid reviewer fan-out unless asked.
