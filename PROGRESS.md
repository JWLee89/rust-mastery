# Progress tracker

Your single source of truth: what you've done, what's due, what keeps biting you. Edit it every session
(it's part of block 5 of the [daily routine](README.md#daily-routine)) and commit it with your work.

- Tick `[x]` when done. In drill tables, write `MM-DD time/errors` (e.g. `03-14 6:40/1`).
- **Drill schedule:** day 1 (first contact), then +3, +7, +14, +30 days. Missed the target? Restart that
  drill at d1 tomorrow. Owned = target time hit twice in a row with zero compiler errors and clippy clean.
- **Exercises:** after passing, rewrite from blank the next day and tick *Redo*. Write `peeked` in Notes if
  you read the solution first; redo those two days later.
- The week-by-week plan is in [ROADMAP.md](ROADMAP.md). The error journal and reflection templates are at the
  [bottom of this file](#error-journal).

## Overview

| Module | Lesson | Exercises | Drills owned | Project | Teach-back |
|---|---|---|---|---|---|
| 00 Toolchain | [ ] | __/17 | __/12 | [ ] | [ ] |
| 01 Basics | [ ] | __/18 | __/12 | [ ] | [ ] |
| 02 Ownership & borrowing | [ ] | __/17 | __/12 | [ ] | [ ] |
| 03 Structs, enums, patterns | [ ] | __/18 | __/13 | [ ] | [ ] |
| 04 Errors, modules, testing | [ ] | __/16 | __/12 | [ ] | [ ] |
| 05 Collections, iterators, closures | [ ] | __/18 | __/14 | [ ] | [ ] |
| 06 Traits & generics | [ ] | __/18 | __/12 | [ ] | [ ] |
| 07 Lifetimes | [ ] | __/15 | __/12 | [ ] | [ ] |
| 08 Smart pointers | [ ] | __/17 | __/14 | [ ] | [ ] |
| 09 Concurrency | [ ] | __/19 | __/12 | [ ] | [ ] |
| 10 Async | [ ] | __/16 | __/12 | [ ] | [ ] |
| 11 Unsafe & internals | [ ] | __/18 | __/13 | [ ] | [ ] |
| 12 Macros & advanced types | [ ] | __/17 | __/13 | [ ] | [ ] |
| 13 Performance | [ ] | __/18 | __/14 | [ ] | [ ] |
| 14 Idioms & API design | [ ] | __/17 | __/14 | [ ] | [ ] |
| 15 Capstone | [ ] | __/17 | __/14 | [ ] | [ ] |
| **Total** | __/16 | __/276 | __/205 | __/16 | __/16 |

### Phase checkpoints (from ROADMAP.md)

- [ ] Phase 1 (end of week 6): M04 D3 and M03 D9 from blank within target time
- [ ] Phase 2 (end of week 13): M05 D12, M07 D5, M08 D12 from blank within target time
- [ ] Phase 3 (end of week 19): M09 D11, M10 D9, M11 D8 from blank within target time
- [ ] Phase 4 (end of week 22): self-review of the M14 project against M14 §9.1 in 15 minutes
- [ ] Phase 5 (end of week 26): capstones 1 and 4 done, retrospective written

---|---|---|---|---|
| | | | | |

---

## Module 00: Toolchain, Workflow & How Rust Compiles

[Lesson](modules/00-toolchain-and-mental-model/README.md) · [Drills](modules/00-toolchain-and-mental-model/drills.md) · [Project](modules/00-toolchain-and-mental-model/project.md) · run: `cargo test -p m00-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 7 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (17)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_hello` | [ ] | [ ] | |
| `ex02_format_basics` | [ ] | [ ] | |
| `ex03_fizzbuzz` | [ ] | [ ] | |
| `ex04_temperature` | [ ] | [ ] | |
| `ex05_debug_printing` | [ ] | [ ] | |
| `ex06_predict_format` | [ ] | [ ] | |
| `ex07_dbg_macro` | [ ] | [ ] | |
| `ex08_writing_tests` | [ ] | [ ] | |
| `ex09_number_formats` | [ ] | [ ] | |
| `ex10_display_impl` | [ ] | [ ] | |
| `ex11_overflow_profiles` | [ ] | [ ] | |
| `ex12_stack_heap_sizes` | [ ] | [ ] | |
| `ex13_pipeline_quiz` | [ ] | [ ] | |
| `ex14_refactor_idiomatic` | [ ] | [ ] | |
| `ex15_test_filters` | [ ] | [ ] | |
| `ex16_table_render` | [ ] | [ ] | |
| `ex17_convert_line` | [ ] | [ ] | |

**Drills (12)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 Toolchain command sheet | | | | | | [ ] |
| D2 FizzBuzz with tests | | | | | | [ ] |
| D3 Temperature conversion | | | | | | [ ] |
| D4 Debug printing | | | | | | [ ] |
| D5 Aligned format row | | | | | | [ ] |
| D6 Leap year and every test shape | | | | | | [ ] |
| D7 Radix round-trip | | | | | | [ ] |
| D8 `Display` for a struct | | | | | | [ ] |
| D9 Collatz with all the test attributes | | | | | | [ ] |
| D10 The pipeline from memory | | | | | | [ ] |
| D11 Parse and convert a temperature line | | | | | | [ ] |
| D12 Write a table to any writer | | | | | | [ ] |

**Project milestones**

- [ ] M1 core conversions (lib)
- [ ] M2 parsing and `Display`
- [ ] M3 the CLI
- [ ] M4 integration tests
- [ ] M5 compiler lab (`LAB.md`)
- [ ] One stretch goal

---

## Module 01: Types, Expressions, Control Flow

[Lesson](modules/01-basics/README.md) · [Drills](modules/01-basics/drills.md) · [Project](modules/01-basics/project.md) · run: `cargo test -p m01-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 10 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (18)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_predict_bindings` | [ ] | [ ] | |
| `ex02_expressions` | [ ] | [ ] | |
| `ex03_digits` | [ ] | [ ] | |
| `ex04_gcd_lcm` | [ ] | [ ] | |
| `ex05_integer_ops` | [ ] | [ ] | |
| `ex06_floats` | [ ] | [ ] | |
| `ex07_chars_bytes` | [ ] | [ ] | |
| `ex08_casts` | [ ] | [ ] | |
| `ex09_collatz` | [ ] | [ ] | |
| `ex10_primes` | [ ] | [ ] | |
| `ex11_binary` | [ ] | [ ] | |
| `ex12_base_conversion` | [ ] | [ ] | |
| `ex13_checked_math` | [ ] | [ ] | |
| `ex14_arrays` | [ ] | [ ] | |
| `ex15_predict_numeric` | [ ] | [ ] | |
| `ex16_predict_sizes` | [ ] | [ ] | |
| `ex17_game_of_life` | [ ] | [ ] | |
| `ex18_modpow_primality` | [ ] | [ ] | |

**Drills (12)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 GCD & LCM, three ways | | | | | | [ ] |
| D2 Digit toolkit with checked math | | | | | | [ ] |
| D3 Expressions: sign, FizzBuzz, grid search | | | | | | [ ] |
| D4 The four overflow families | | | | | | [ ] |
| D5 Sieve of Eratosthenes | | | | | | [ ] |
| D6 Casts table from memory | | | | | | [ ] |
| D7 Float hygiene | | | | | | [ ] |
| D8 Collatz with `loop`-break-value | | | | | | [ ] |
| D9 Binary by hand | | | | | | [ ] |
| D10 Base conversion 2..=36 | | | | | | [ ] |
| D11 Array katas | | | | | | [ ] |
| D12 Fast power and `pow_mod` | | | | | | [ ] |

**Project milestones**

- [ ] M1 `parse_int` + 15 tests
- [ ] M2 `info` + `base`
- [ ] M3 `factor` + `primes` (timed)
- [ ] M4 `collatz` + `float`
- [ ] M5 robustness, pedantic clippy, README
- [ ] One stretch goal

---

## Module 02: Ownership, Borrowing & Slices (the core of Rust)

[Lesson](modules/02-ownership-borrowing/README.md) · [Drills](modules/02-ownership-borrowing/drills.md) · [Project](modules/02-ownership-borrowing/project.md) · run: `cargo test -p m02-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 14 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (17)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_predict_drop_order` | [ ] | [ ] | |
| `ex02_borrowing_signatures` | [ ] | [ ] | |
| `ex03_first_word` | [ ] | [ ] | |
| `ex04_word_stats` | [ ] | [ ] | |
| `ex05_reverse_words` | [ ] | [ ] | |
| `ex06_palindromes` | [ ] | [ ] | |
| `ex07_utf8` | [ ] | [ ] | |
| `ex08_rotate` | [ ] | [ ] | |
| `ex09_dedup` | [ ] | [ ] | |
| `ex10_two_pointers` | [ ] | [ ] | |
| `ex11_split_at_mut` | [ ] | [ ] | |
| `ex12_binary_search` | [ ] | [ ] | |
| `ex13_mem_take` | [ ] | [ ] | |
| `ex14_ownership_apis` | [ ] | [ ] | |
| `ex15_raii_guards` | [ ] | [ ] | |
| `ex16_no_clone_refactor` | [ ] | [ ] | |
| `ex17_zero_copy_tokenizer` | [ ] | [ ] | |

**Drills (12)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 Drop order demonstrator | | | | | | [ ] |
| D2 The three parameter modes | | | | | | [ ] |
| D3 first_word two ways | | | | | | [ ] |
| D4 Word stats with zero allocation | | | | | | [ ] |
| D5 Reverse words in place | | | | | | [ ] |
| D6 Palindrome on chars | | | | | | [ ] |
| D7 UTF-8-safe truncation | | | | | | [ ] |
| D8 Rotate in place, three reversals | | | | | | [ ] |
| D9 Dedup in place, non-Copy elements | | | | | | [ ] |
| D10 get_two_mut via split_at_mut | | | | | | [ ] |
| D11 mem::take / replace state machine | | | | | | [ ] |
| D12 Binary search returning a slice | | | | | | [ ] |

**Project milestones**

- [ ] M1 `Record<'a>`, `parse_line`, `count`
- [ ] M2 `fields`/`get`, `filter`
- [ ] M3 `top`, `slowest`, truncation, `Report`
- [ ] M4 `redact`, clone audit, lints, README
- [ ] One stretch goal

---

## Module 03: Structs, Enums, Pattern Matching, Option & Result

[Lesson](modules/03-structs-enums-patterns/README.md) · [Drills](modules/03-structs-enums-patterns/drills.md) · [Project](modules/03-structs-enums-patterns/project.md) · run: `cargo test -p m03-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 10 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (18)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_structs_basics` | [ ] | [ ] | |
| `ex02_newtypes_and_update` | [ ] | [ ] | |
| `ex03_shapes` | [ ] | [ ] | |
| `ex04_traffic_light` | [ ] | [ ] | |
| `ex05_parse_commands` | [ ] | [ ] | |
| `ex06_option_inventory` | [ ] | [ ] | |
| `ex07_slice_patterns` | [ ] | [ ] | |
| `ex08_pattern_toolbox` | [ ] | [ ] | |
| `ex09_binding_modes` | [ ] | [ ] | |
| `ex10_let_else_and_chains` | [ ] | [ ] | |
| `ex11_combinators` | [ ] | [ ] | |
| `ex12_combinator_refactor` | [ ] | [ ] | |
| `ex13_enum_layout` | [ ] | [ ] | |
| `ex14_expr_tree` | [ ] | [ ] | |
| `ex15_json_value` | [ ] | [ ] | |
| `ex16_vending_machine` | [ ] | [ ] | |
| `ex17_illegal_states` | [ ] | [ ] | |
| `ex18_expr_parser` | [ ] | [ ] | |

**Drills (13)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 Point & Rect with methods | | | | | | [ ] |
| D2 Newtype + config with struct update | | | | | | [ ] |
| D3 Shape enum | | | | | | [ ] |
| D4 Size table from memory | | | | | | [ ] |
| D5 Slice-pattern toolkit | | | | | | [ ] |
| D6 Pattern classifier | | | | | | [ ] |
| D7 Config-line parser with let-else / let chains | | | | | | [ ] |
| D8 Six combinator one-liners | | | | | | [ ] |
| D9 Command parser | | | | | | [ ] |
| D10 Ladder-to-combinator refactor | | | | | | [ ] |
| D11 Door state machine, two styles | | | | | | [ ] |
| D12 Boxed expression tree | | | | | | [ ] |
| D13 Tiny stack VM | | | | | | [ ] |

**Project milestones**

- [ ] M1 world model
- [ ] M2 command parser + tests
- [ ] M3 `Game::step` + `render`, playable
- [ ] M4 win/death/quit, `save`, scripted test
- [ ] One stretch goal

---

## Module 04: Error Handling, Modules, Crates & Testing

[Lesson](modules/04-errors-modules-testing/README.md) · [Drills](modules/04-errors-modules-testing/drills.md) · [Project](modules/04-errors-modules-testing/project.md) · run: `cargo test -p m04-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 9 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (16)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_panic_or_result` | [ ] | [ ] | |
| `ex02_question_mark` | [ ] | [ ] | |
| `ex03_custom_error_enum` | [ ] | [ ] | |
| `ex04_from_conversions` | [ ] | [ ] | |
| `ex05_source_chain` | [ ] | [ ] | |
| `ex06_box_dyn_error` | [ ] | [ ] | |
| `ex07_opaque_error_kind` | [ ] | [ ] | |
| `ex08_context_ext` | [ ] | [ ] | |
| `ex09_config_parser` | [ ] | [ ] | |
| `ex10_module_tree` | [ ] | [ ] | |
| `ex11_predict_the_output` | [ ] | [ ] | |
| `ex12_panics_and_result_tests` | [ ] | [ ] | |
| `ex13_write_tests_mutants` | [ ] | [ ] | |
| `ex14_doc_tests` | [ ] | [ ] | |
| `ex15_cli_parser` | [ ] | [ ] | |
| `ex16_error_report` | [ ] | [ ] | |

**Drills (12)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 `?` by hand | | | | | | [ ] |
| D2 Leaf error enum | | | | | | [ ] |
| D3 Wrapping enum: two `From`s and `source()` | | | | | | [ ] |
| D4 Chain walker | | | | | | [ ] |
| D5 `BoxError` application code + downcast | | | | | | [ ] |
| D6 Module tree with every visibility | | | | | | [ ] |
| D7 A test module that means it | | | | | | [ ] |
| D8 `.context()` extension trait | | | | | | [ ] |
| D9 Opaque error, one word wide | | | | | | [ ] |
| D10 Line-numbered `key=value` parser | | | | | | [ ] |
| D11 The `Report` type | | | | | | [ ] |
| D12 Mini argument parser | | | | | | [ ] |

**Project milestones**

- [ ] M1 schema and config parsing
- [ ] M2 validation engine
- [ ] M3 the binary
- [ ] M4 integration tests and polish
- [ ] One stretch goal

---

## Module 05: Collections, Iterators & Closures

[Lesson](modules/05-collections-iterators-closures/README.md) · [Drills](modules/05-collections-iterators-closures/drills.md) · [Project](modules/05-collections-iterators-closures/project.md) · run: `cargo test -p m05-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 5 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (18)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_vec_toolkit` | [ ] | [ ] | |
| `ex02_growth_and_strings` | [ ] | [ ] | |
| `ex03_predict_laziness` | [ ] | [ ] | |
| `ex04_iter_rewrites` | [ ] | [ ] | |
| `ex05_two_sum` | [ ] | [ ] | |
| `ex06_word_freq` | [ ] | [ ] | |
| `ex07_group_anagrams` | [ ] | [ ] | |
| `ex08_collect_results` | [ ] | [ ] | |
| `ex09_fibonacci` | [ ] | [ ] | |
| `ex10_step_range` | [ ] | [ ] | |
| `ex11_timeseries_iter` | [ ] | [ ] | |
| `ex12_closures` | [ ] | [ ] | |
| `ex13_memoize` | [ ] | [ ] | |
| `ex14_intervals` | [ ] | [ ] | |
| `ex15_sliding_window_max` | [ ] | [ ] | |
| `ex16_dijkstra` | [ ] | [ ] | |
| `ex17_lru_cache` | [ ] | [ ] | |
| `ex18_btree_range` | [ ] | [ ] | |

**Drills (14)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 Vec growth logger | | | | | | [ ] |
| D2 Word count + top-k | | | | | | [ ] |
| D3 Two-sum | | | | | | [ ] |
| D4 Group anagrams | | | | | | [ ] |
| D5 Fibonacci iterator | | | | | | [ ] |
| D6 Double-ended Countdown | | | | | | [ ] |
| D7 Parse-all with `collect` into `Result` | | | | | | [ ] |
| D8 Closure factories | | | | | | [ ] |
| D9 Memoizing closure | | | | | | [ ] |
| D10 Merge intervals | | | | | | [ ] |
| D11 Sliding window max | | | | | | [ ] |
| D12 Dijkstra | | | | | | [ ] |
| D13 `IntoIterator` for your type, and a hand-desugared `for` | | | | | | [ ] |
| D14 Desugar a closure by hand | | | | | | [ ] |

**Project milestones**

- [ ] M1 parse and count
- [ ] M2 point queries
- [ ] M3 ordered and windowed queries
- [ ] M4 closure filters (`--where`)
- [ ] M5 performance pass (1M lines)
- [ ] One stretch goal

---

## Module 06: Traits & Generics (static and dynamic dispatch)

[Lesson](modules/06-traits-generics/README.md) · [Drills](modules/06-traits-generics/drills.md) · [Project](modules/06-traits-generics/project.md) · run: `cargo test -p m06-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 9 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (18)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_shapes` | [ ] | [ ] | |
| `ex02_display_fromstr` | [ ] | [ ] | |
| `ex03_vector_ops` | [ ] | [ ] | |
| `ex04_generic_stack` | [ ] | [ ] | |
| `ex05_generic_bounds` | [ ] | [ ] | |
| `ex06_priority_ord` | [ ] | [ ] | |
| `ex07_hash_eq` | [ ] | [ ] | |
| `ex08_conversions` | [ ] | [ ] | |
| `ex09_plugin_registry` | [ ] | [ ] | |
| `ex10_extension_traits` | [ ] | [ ] | |
| `ex11_sealed_units` | [ ] | [ ] | |
| `ex12_borrow_lookup` | [ ] | [ ] | |
| `ex13_newtypes_deref` | [ ] | [ ] | |
| `ex14_assoc_types` | [ ] | [ ] | |
| `ex15_supertraits_upcasting` | [ ] | [ ] | |
| `ex16_dispatch_sizes` | [ ] | [ ] | |
| `ex17_const_matrix` | [ ] | [ ] | |
| `ex18_dyn_compat_surgery` | [ ] | [ ] | |

**Drills (12)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 Shape trait, generic and dyn | | | | | | [ ] |
| D2 `Display` + `FromStr` round trip | | | | | | [ ] |
| D3 `impl Trait` and edition-2024 captures | | | | | | [ ] |
| D4 Plugin registry skeleton | | | | | | [ ] |
| D5 Manual `Ord` for a priority + `BinaryHeap` | | | | | | [ ] |
| D6 Hash/Eq-consistent case-insensitive key | | | | | | [ ] |
| D7 `From`, `TryFrom`, and `?` | | | | | | [ ] |
| D8 `Vector2` operators | | | | | | [ ] |
| D9 Implement `Iterator` + an extension trait | | | | | | [ ] |
| D10 `clone_box`: cloneable `Box<dyn Trait>` | | | | | | [ ] |
| D11 Sealed trait + `PhantomData` units | | | | | | [ ] |
| D12 `Borrow`-aware newtype key | | | | | | [ ] |

**Project milestones**

- [ ] M1 core types
- [ ] M2 sinks + `Logger`
- [ ] M3 generic filters/formatters, `ResultExt`, sealed trait
- [ ] M4 benchmark + write-up
- [ ] One stretch goal

---

## Module 07: Lifetimes Deep Dive & Winning Against the Borrow Checker

[Lesson](modules/07-lifetimes/README.md) · [Drills](modules/07-lifetimes/drills.md) · [Project](modules/07-lifetimes/project.md) · run: `cargo test -p m07-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 17 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (15)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_longest` | [ ] | [ ] | |
| `ex02_elision` | [ ] | [ ] | |
| `ex03_excerpt` | [ ] | [ ] | |
| `ex04_tokenizer` | [ ] | [ ] | |
| `ex05_kv_parser` | [ ] | [ ] | |
| `ex06_split_borrows` | [ ] | [ ] | |
| `ex07_str_split` | [ ] | [ ] | |
| `ex08_static` | [ ] | [ ] | |
| `ex09_bounds_and_capture` | [ ] | [ ] | |
| `ex10_returning_iterators` | [ ] | [ ] | |
| `ex11_hrtb` | [ ] | [ ] | |
| `ex12_variance` | [ ] | [ ] | |
| `ex13_arena_graph` | [ ] | [ ] | |
| `ex14_cache_entry` | [ ] | [ ] | |
| `ex15_polonius_workarounds` | [ ] | [ ] | |

**Drills (12)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 longest and friends | | | | | | [ ] |
| D2 elision flash-cards | | | | | | [ ] |
| D3 `Excerpt<'a>` view | | | | | | [ ] |
| D4 zero-copy `Tokenizer<'a>` | | | | | | [ ] |
| D5 `StrSplit<'h, 'd>` | | | | | | [ ] |
| D6 `'static`: spawn vs scope, and a `TypeMap` | | | | | | [ ] |
| D7 variance | | | | | | [ ] |
| D8 higher-ranked bounds | | | | | | [ ] |
| D9 returning borrowing iterators | | | | | | [ ] |
| D10 split borrows | | | | | | [ ] |
| D11 arena graph | | | | | | [ ] |
| D12 entry API and problem case #3 | | | | | | [ ] |

**Project milestones**

- [ ] M1 `Fields<'a>` + `Record<'a>`
- [ ] M2 `ParseError<'a>` + whole-file parser
- [ ] M3 `Lexer<'q>`, `Query<'q>`, evaluation
- [ ] M4 `Index<'a>` + `QueryCache`
- [ ] M5 parallel parse, CLI, benchmark
- [ ] One stretch goal

---

## Module 08: Smart Pointers, Interior Mutability & Data Structures

[Lesson](modules/08-smart-pointers-interior-mutability/README.md) · [Drills](modules/08-smart-pointers-interior-mutability/drills.md) · [Project](modules/08-smart-pointers-interior-mutability/project.md) · run: `cargo test -p m08-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 12 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (17)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_box_recursive` | [ ] | [ ] | |
| `ex02_box_dyn` | [ ] | [ ] | |
| `ex03_rc_counter` | [ ] | [ ] | |
| `ex04_cell` | [ ] | [ ] | |
| `ex05_refcell_memo` | [ ] | [ ] | |
| `ex06_cow` | [ ] | [ ] | |
| `ex07_once` | [ ] | [ ] | |
| `ex08_drop_order` | [ ] | [ ] | |
| `ex09_stack_list` | [ ] | [ ] | |
| `ex10_persistent_list` | [ ] | [ ] | |
| `ex11_bst` | [ ] | [ ] | |
| `ex12_observer_weak` | [ ] | [ ] | |
| `ex13_tree_parent` | [ ] | [ ] | |
| `ex14_doubly_linked` | [ ] | [ ] | |
| `ex15_arena_tree` | [ ] | [ ] | |
| `ex16_arena_graph` | [ ] | [ ] | |
| `ex17_build_refcell` | [ ] | [ ] | |

**Drills (14)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 `Box` expression tree | | | | | | [ ] |
| D2 `Rc`/`Weak` count flash-cards | | | | | | [ ] |
| D3 Shared clicker | | | | | | [ ] |
| D4 Memoized `fib` behind `&self` | | | | | | [ ] |
| D5 `Cow` escape + clamp | | | | | | [ ] |
| D6 Initialize once | | | | | | [ ] |
| D7 `Defer` + drop order | | | | | | [ ] |
| D8 `Stack<T>` core | | | | | | [ ] |
| D9 `Stack<T>` iterators | | | | | | [ ] |
| D10 BST with a cursor | | | | | | [ ] |
| D11 Tree with `Weak` parents | | | | | | [ ] |
| D12 Arena graph | | | | | | [ ] |
| D13 `MyRefCell` on `UnsafeCell` | | | | | | [ ] |
| D14 Observer bus with `Weak` | | | | | | [ ] |

**Project milestones**

- [ ] M1 `Cow`/`OnceLock`/`Cell` helpers + `Cache` trait
- [ ] M2 v1 `Rc<RefCell>` list skeleton
- [ ] M3 v1 complete + `Weak` listeners
- [ ] M4 v2 arena version
- [ ] M5 benchmark + `DESIGN.md`
- [ ] One stretch goal

---

## Module 09: Fearless Concurrency: Threads, Sync, Atomics

[Lesson](modules/09-concurrency/README.md) · [Drills](modules/09-concurrency/drills.md) · [Project](modules/09-concurrency/project.md) · run: `cargo test -p m09-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 7 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (19)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_spawn_join` | [ ] | [ ] | |
| `ex02_scoped_parallel_sum` | [ ] | [ ] | |
| `ex03_send_sync_predict` | [ ] | [ ] | |
| `ex04_arc_mutex_poison` | [ ] | [ ] | |
| `ex05_word_count_channels` | [ ] | [ ] | |
| `ex06_sync_channel_pipeline` | [ ] | [ ] | |
| `ex07_barrier_phases` | [ ] | [ ] | |
| `ex08_atomic_stats` | [ ] | [ ] | |
| `ex09_cache_padded` | [ ] | [ ] | |
| `ex10_cas_loops` | [ ] | [ ] | |
| `ex11_spinlock` | [ ] | [ ] | |
| `ex12_bounded_queue` | [ ] | [ ] | |
| `ex13_oneshot` | [ ] | [ ] | |
| `ex14_rwlock_cache` | [ ] | [ ] | |
| `ex15_semaphore` | [ ] | [ ] | |
| `ex16_thread_pool` | [ ] | [ ] | |
| `ex17_dining_philosophers` | [ ] | [ ] | |
| `ex18_parallel_merge_sort` | [ ] | [ ] | |
| `ex19_park_event` | [ ] | [ ] | |

**Drills (12)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 spawn, join in order, panic message | | | | | | [ ] |
| D2 scoped sum and in-place update | | | | | | [ ] |
| D3 shared counter two ways | | | | | | [ ] |
| D4 fan-in with mpsc | | | | | | [ ] |
| D5 two-stage bounded pipeline | | | | | | [ ] |
| D6 CAS loops | | | | | | [ ] |
| D7 message-passing flag | | | | | | [ ] |
| D8 spinlock with guard | | | | | | [ ] |
| D9 bounded blocking queue | | | | | | [ ] |
| D10 semaphore with RAII permit | | | | | | [ ] |
| D11 thread pool | | | | | | [ ] |
| D12 deadlock-free transfer | | | | | | [ ] |

**Project milestones**

- [ ] M1 sequential baseline
- [ ] M2 work queue + fixed workers
- [ ] M3 parallel traversal + termination
- [ ] M4 stats and cancellation
- [ ] M5 measure and tune
- [ ] One stretch goal

---

## Module 10: Async Rust from First Principles

[Lesson](modules/10-async/README.md) · [Drills](modules/10-async/drills.md) · [Project](modules/10-async/project.md) · run: `cargo test -p m10-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 9 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (16)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_ready_and_poll` | [ ] | [ ] | |
| `ex02_countdown` | [ ] | [ ] | |
| `ex03_block_on` | [ ] | [ ] | |
| `ex04_yield_now` | [ ] | [ ] | |
| `ex05_state_machine` | [ ] | [ ] | |
| `ex06_lazy_futures` | [ ] | [ ] | |
| `ex07_join` | [ ] | [ ] | |
| `ex08_select` | [ ] | [ ] | |
| `ex09_timer` | [ ] | [ ] | |
| `ex10_pin` | [ ] | [ ] | |
| `ex11_spawner` | [ ] | [ ] | |
| `ex12_async_channel` | [ ] | [ ] | |
| `ex13_cancellation` | [ ] | [ ] | |
| `ex14_async_traits` | [ ] | [ ] | |
| `ex15_stream` | [ ] | [ ] | |
| `ex16_spawn_blocking` | [ ] | [ ] | |

**Drills (12)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 `Ready<T>` and polling by hand | | | | | | [ ] |
| D2 `YieldNow` and `Countdown` | | | | | | [ ] |
| D3 Desugar an `async fn` by hand | | | | | | [ ] |
| D4 `block_on` | | | | | | [ ] |
| D5 `TimerFuture` | | | | | | [ ] |
| D6 Pin drill | | | | | | [ ] |
| D7 `join2` | | | | | | [ ] |
| D8 `select2` + `race` | | | | | | [ ] |
| D9 Multi-task executor | | | | | | [ ] |
| D10 Async oneshot channel | | | | | | [ ] |
| D11 `Stream` + `next()` + `Ticks` | | | | | | [ ] |
| D12 `spawn_blocking` + guard-across-await fix | | | | | | [ ] |

**Project milestones**

- [ ] M1 `block_on` + `spawn` + `JoinHandle`
- [ ] M2 timers, `sleep`, `timeout`, join/select
- [ ] M3 bounded `mpsc` + `oneshot`
- [ ] M4 panics, abort, `spawn_blocking`
- [ ] M5 pipeline binary + graceful shutdown
- [ ] One stretch goal

---

## Module 11: Unsafe Rust, Memory Layout & Building std Types from Scratch

[Lesson](modules/11-unsafe-and-internals/README.md) · [Drills](modules/11-unsafe-and-internals/drills.md) · [Project](modules/11-unsafe-and-internals/project.md) · run: `cargo test -p m11-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 12 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (18)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_layout_predict` | [ ] | [ ] | |
| `ex02_raw_pointers` | [ ] | [ ] | |
| `ex03_split_at_mut` | [ ] | [ ] | |
| `ex04_safe_abstraction` | [ ] | [ ] | |
| `ex05_repr_and_bytes` | [ ] | [ ] | |
| `ex06_maybe_uninit` | [ ] | [ ] | |
| `ex07_manually_drop` | [ ] | [ ] | |
| `ex08_alloc_layout` | [ ] | [ ] | |
| `ex09_mybox` | [ ] | [ ] | |
| `ex10_myvec` | [ ] | [ ] | |
| `ex11_myvec_into_iter` | [ ] | [ ] | |
| `ex12_myrc` | [ ] | [ ] | |
| `ex13_bump_arena` | [ ] | [ ] | |
| `ex14_arrayvec` | [ ] | [ ] | |
| `ex15_slice_iter` | [ ] | [ ] | |
| `ex16_send_sync` | [ ] | [ ] | |
| `ex17_ffi` | [ ] | [ ] | |
| `ex18_cells_and_statics` | [ ] | [ ] | |

**Drills (13)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 Raw-pointer walking | | | | | | [ ] |
| D2 `split_at_mut` and `get_many_mut` | | | | | | [ ] |
| D3 `AsciiStr` and `Opcode` | | | | | | [ ] |
| D4 Layout flash cards | | | | | | [ ] |
| D5 `align_up` and `repr_c_layout` | | | | | | [ ] |
| D6 `array_from_fn` with a drop guard | | | | | | [ ] |
| D7 `MyBox<T>` | | | | | | [ ] |
| D8 `RawVec<T>` + `MyVec<T>` | | | | | | [ ] |
| D9 `MyRc<T>` + `MyWeak<T>` | | | | | | [ ] |
| D10 `MyCell<T>` and globals without `static mut` | | | | | | [ ] |
| D11 Bump arena | | | | | | [ ] |
| D12 `ArrayVec<T, N>` | | | | | | [ ] |
| D13 FFI round trip | | | | | | [ ] |

**Project milestones**

- [ ] M1 `SmallVec` inline + Miri
- [ ] M2 `SmallVec` spilling + panic safety
- [ ] M3 `LruCache`
- [ ] M4 `CountingAlloc`
- [ ] M5 C API + Miri (Stacked and Tree Borrows)
- [ ] One stretch goal

---

## Module 12: Macros, Advanced Types & Type-Level Design

[Lesson](modules/12-macros-and-advanced-types/README.md) · [Drills](modules/12-macros-and-advanced-types/drills.md) · [Project](modules/12-macros-and-advanced-types/project.md) · run: `cargo test -p m12-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 10 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (17)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_hashmap_macro` | [ ] | [ ] | |
| `ex02_strings_macro` | [ ] | [ ] | |
| `ex03_count_macros` | [ ] | [ ] | |
| `ex04_impl_for_many` | [ ] | [ ] | |
| `ex05_hygiene_and_crate` | [ ] | [ ] | |
| `ex06_newtype_macro` | [ ] | [ ] | |
| `ex07_display_enum` | [ ] | [ ] | |
| `ex08_tt_muncher` | [ ] | [ ] | |
| `ex09_std_macros` | [ ] | [ ] | |
| `ex10_aliases_and_never` | [ ] | [ ] | |
| `ex11_dst_and_sized` | [ ] | [ ] | |
| `ex12_typestate_builder` | [ ] | [ ] | |
| `ex13_units_phantom` | [ ] | [ ] | |
| `ex14_const_matrix` | [ ] | [ ] | |
| `ex15_lending_iterator` | [ ] | [ ] | |
| `ex16_any_typemap` | [ ] | [ ] | |
| `ex17_fn_pointers_closures` | [ ] | [ ] | |

**Drills (13)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 `hashmap!` | | | | | | [ ] |
| D2 `my_vec!` | | | | | | [ ] |
| D3 `count!` and `max_of!` | | | | | | [ ] |
| D4 Single evaluation, `assert_eq!`, `$crate` | | | | | | [ ] |
| D5 `impl_named!` | | | | | | [ ] |
| D6 `display_enum!` | | | | | | [ ] |
| D7 `!`, `Infallible`, `?Sized`, DST struct | | | | | | [ ] |
| D8 Typestate builder | | | | | | [ ] |
| D9 Units of measure | | | | | | [ ] |
| D10 Const-generic `Matrix<R, C>` | | | | | | [ ] |
| D11 Lending iterator | | | | | | [ ] |
| D12 `TypeMap` | | | | | | [ ] |
| D13 Callables | | | | | | [ ] |

**Project milestones**

- [ ] M1 `CliError`, `newtype!`, basic `args!`
- [ ] M2 defaults, options, `help()`, units
- [ ] M3 `commands!` + `compile_error!`
- [ ] M4 typestate `App` builder
- [ ] M5 tests, docs, grammar README
- [ ] One stretch goal

---

## Module 13: Performance Engineering in Rust

[Lesson](modules/13-performance-engineering/README.md) · [Drills](modules/13-performance-engineering/drills.md) · [Project](modules/13-performance-engineering/project.md) · run: `cargo test -p m13-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 4 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (18)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_bench_harness` | [ ] | [ ] | |
| `ex02_word_count` | [ ] | [ ] | |
| `ex03_buffer_reuse` | [ ] | [ ] | |
| `ex04_capacity_and_shrink` | [ ] | [ ] | |
| `ex05_array_vec` | [ ] | [ ] | |
| `ex06_soa_particles` | [ ] | [ ] | |
| `ex07_dot_chunks_exact` | [ ] | [ ] | |
| `ex08_parse_bytes` | [ ] | [ ] | |
| `ex09_array_lookup` | [ ] | [ ] | |
| `ex10_search_small` | [ ] | [ ] | |
| `ex11_buffered_output` | [ ] | [ ] | |
| `ex12_precompute_memo` | [ ] | [ ] | |
| `ex13_bitset` | [ ] | [ ] | |
| `ex14_branchless` | [ ] | [ ] | |
| `ex15_fx_hash` | [ ] | [ ] | |
| `ex16_dispatch` | [ ] | [ ] | |
| `ex17_parallel` | [ ] | [ ] | |
| `ex18_flat_grid` | [ ] | [ ] | |

**Drills (14)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 A `bench` function | | | | | | [ ] |
| D2 Amdahl | | | | | | [ ] |
| D3 Reused buffers over a reader | | | | | | [ ] |
| D4 `write!` into a reused `String` | | | | | | [ ] |
| D5 SoA particles | | | | | | [ ] |
| D6 Dot product with `as_chunks` and 8 accumulators | | | | | | [ ] |
| D7 `ints()`: every integer in a byte slice | | | | | | [ ] |
| D8 Arrays instead of `HashMap` | | | | | | [ ] |
| D9 Fast output `main` | | | | | | [ ] |
| D10 Memoized recursion | | | | | | [ ] |
| D11 Bitset | | | | | | [ ] |
| D12 FxHasher | | | | | | [ ] |
| D13 Scoped-thread parallel sum | | | | | | [ ] |
| D14 Flat grid | | | | | | [ ] |

**Project milestones**

- [ ] M0 generator + naive baseline
- [ ] M1 measure and profile
- [ ] M2 allocation and parsing
- [ ] M3 data structures
- [ ] M4 parallelism and build tuning
- [ ] One stretch goal

---

## Module 14: Idiomatic Rust, API Design & Production Practices

[Lesson](modules/14-idioms-api-design/README.md) · [Drills](modules/14-idioms-api-design/drills.md) · [Project](modules/14-idioms-api-design/project.md) · run: `cargo test -p m14-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 7 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (17)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_naming` | [ ] | [ ] | |
| `ex02_generic_inputs` | [ ] | [ ] | |
| `ex03_bool_params` | [ ] | [ ] | |
| `ex04_stringly_typed` | [ ] | [ ] | |
| `ex05_clone_spam` | [ ] | [ ] | |
| `ex06_newtypes` | [ ] | [ ] | |
| `ex07_must_use` | [ ] | [ ] | |
| `ex08_default_config` | [ ] | [ ] | |
| `ex09_builder` | [ ] | [ ] | |
| `ex10_raii_guards` | [ ] | [ ] | |
| `ex11_iterator_api` | [ ] | [ ] | |
| `ex12_error_design` | [ ] | [ ] | |
| `ex13_repository` | [ ] | [ ] | |
| `ex14_table_driven` | [ ] | [ ] | |
| `ex15_ownership_over_rc_refcell` | [ ] | [ ] | |
| `ex16_headers_api` | [ ] | [ ] | |
| `ex17_ports_and_adapters` | [ ] | [ ] | |

**Drills (14)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 Naming conventions: `as_` / `to_` / `into_`, getters, iterators, constructors | | | | | | [ ] |
| D2 Generic inputs: `&[T]`, `&str`, `AsRef`, `Into` | | | | | | [ ] |
| D3 `Cow`: borrow on the fast path, allocate only when needed | | | | | | [ ] |
| D4 Parse, don't validate: `Port` newtype | | | | | | [ ] |
| D5 Owned (consuming) builder with validation | | | | | | [ ] |
| D6 `&mut` builder (the `std::process::Command` style) | | | | | | [ ] |
| D7 RAII: `ScopeGuard` / `defer` | | | | | | [ ] |
| D8 Iterator-returning API | | | | | | [ ] |
| D9 Library error enum | | | | | | [ ] |
| D10 `#[must_use]` on functions and types | | | | | | [ ] |
| D11 Table-driven test + hand-rolled property test | | | | | | [ ] |
| D12 Repository trait + in-memory adapter | | | | | | [ ] |
| D13 Ports & adapters: `Clock` + `FakeClock` + rate limiter | | | | | | [ ] |
| D14 Lints and formatting config from memory | | | | | | [ ] |

**Project milestones**

- [ ] M1 workspace, lints, `Slug`/`TargetUrl`
- [ ] M2 ports, adapters, config, builder
- [ ] M3 queries, metrics, error polish
- [ ] M4 file store adapter
- [ ] M5 thin CLI, property test, self-review
- [ ] One stretch goal

---

## Module 15: Capstone: Build Real Systems by Hand

[Lesson](modules/15-capstone-systems/README.md) · [Drills](modules/15-capstone-systems/drills.md) · [Project](modules/15-capstone-systems/project.md) · run: `cargo test -p m15-exercises`

**Started:** ____  **Finished:** ____

- [ ] Lesson read (all sections, code blocks typed and run)
- [ ] Self-check questions answered without peeking
- [ ] All 8 `broken/` files fixed (and redone from memory once)
- [ ] Teach-it-back page written

**Exercises (17)** — mark `peeked` if you read the solution before passing; tick *redo* after rewriting it from blank a day later.

| Exercise | Solved | Redo from blank | Notes |
|---|---|---|---|
| `ex01_ring_buffer` | [ ] | [ ] | |
| `ex02_token_bucket` | [ ] | [ ] | |
| `ex03_lru_cache` | [ ] | [ ] | |
| `ex04_trie_autocomplete` | [ ] | [ ] | |
| `ex05_regex_matcher` | [ ] | [ ] | |
| `ex06_consistent_hash` | [ ] | [ ] | |
| `ex07_resp_parser` | [ ] | [ ] | |
| `ex08_command_parser` | [ ] | [ ] | |
| `ex09_kv_engine` | [ ] | [ ] | |
| `ex10_lexer` | [ ] | [ ] | |
| `ex11_pratt_parser` | [ ] | [ ] | |
| `ex12_evaluator` | [ ] | [ ] | |
| `ex13_bytecode_vm` | [ ] | [ ] | |
| `ex14_log_record` | [ ] | [ ] | |
| `ex15_log_kv_store` | [ ] | [ ] | |
| `ex16_thread_pool` | [ ] | [ ] | |
| `ex17_http_parser` | [ ] | [ ] | |

**Drills (14)** — record date and `time/errors`, e.g. `03-14 6:40/1`. Owned = target hit twice in a row, zero errors.

| Drill | d1 | d3 | d7 | d14 | d30 | Owned |
|---|---|---|---|---|---|---|
| D1 ring buffer | | | | | | [ ] |
| D2 token bucket | | | | | | [ ] |
| D3 LRU cache | | | | | | [ ] |
| D4 trie autocomplete | | | | | | [ ] |
| D5 regex matcher | | | | | | [ ] |
| D6 consistent-hash ring | | | | | | [ ] |
| D7 incremental RESP parser | | | | | | [ ] |
| D8 Pratt parser + evaluator | | | | | | [ ] |
| D9 append-only KV log | | | | | | [ ] |
| D10 thread pool | | | | | | [ ] |
| D11 HTTP request-head parser | | | | | | [ ] |
| D12 union-find | | | | | | [ ] |
| D13 Bloom filter | | | | | | [ ] |
| D14 requirements-to-design write-up | | | | | | [ ] |

**Project milestones**

- [ ] Capstone 1 `bitkv`: DESIGN.md + M1
- [ ] Capstone 1: M2–M3 (segments, compaction)
- [ ] Capstone 1: M4–M5 (hints, lock, bench)
- [ ] Capstone 4 interpreter: DESIGN.md + M1–M2
- [ ] Capstone 4: M3–M5 (tree-walker, bytecode, VM)
- [ ] Capstone season: capstone 2 `minihttpd`
- [ ] Capstone season: capstone 3 `redlite`
- [ ] Capstone season: capstone 5 `rgrep` (parallel recursive searcher)
- [ ] Capstone season: capstone 6 (A) ECS game loop or (B) in-memory SQL engine
- [ ] Retrospective written


---

## System-design katas (Module 15, K1–K30)

Write the list of K numbers you've done, with dates: ______________________________________________

---

## Error journal

One entry per lesson the compiler, a failing test, or Miri teaches you. Review it on every weekly review
day. **Three occurrences of the same error means it becomes a drill:** write the broken code from memory,
predict the message, then fix it.

### Template

```markdown
### YYYY-MM-DD · E0XXX (or: test failure / Miri / clippy::lint_name) · module NN exNN
- **What I wrote:** (the 1–5 lines that triggered it)
- **What the compiler said:** (first line of the error, plus the key `note:`/`help:`)
- **Why it's wrong:** (in my own words: which rule did I break?)
- **The fix:** (the code)
- **The rule / pattern to remember:** (one sentence; link to the lesson section or CHEATSHEET.md row)
- **Seen before?** (count: 1 / 2 / 3 → make it a drill)
```

### Example

```markdown
### 2027-01-20 · E0502 · module 02 ex09
- **What I wrote:** `for x in &v { if *x > 3 { v.push(*x); } }`
- **What the compiler said:** cannot borrow `v` as mutable because it is also borrowed as immutable
- **Why it's wrong:** the `for` loop holds `&v` for its whole body; `push` needs `&mut v` and could
  reallocate the buffer the iterator points into (aliasing XOR mutability).
- **The fix:** `let extra: Vec<_> = v.iter().copied().filter(|&x| x > 3).collect(); v.extend(extra);`
- **The rule:** don't mutate a collection while iterating it; collect first, or iterate by index.
- **Seen before?** 1
```

### My entries

(Add newest at the top.)

---

## Weekly reflection template

Copy this block for each weekly review day.

```markdown
### Week NN (YYYY-MM-DD) · modules: __ · hours this week: __

**Plan vs actual:** on track / ahead / behind by __ days (if behind, shift the roadmap; don't skip review)

**Drills**
- Due this week: __ · done: __ · hit target: __ · newly owned: __
- Slowest relative to target (do again tomorrow): __
- Evergreen drill done today: __ (time/errors)

**Exercises & project**
- Exercises solved: __ · redone from blank: __ · peeked: __ (which, and why I got stuck)
- Project milestone reached: __

**Understanding**
- The one concept that clicked this week (explain in 2–3 sentences, from memory):
- The one thing still fuzzy (becomes next week's extra drill / re-read):
- Most frequent error-journal entry this week:

**Teach-it-back:** could I explain this week's core idea to a colleague without notes? yes / partly / no

**Next week:** first study day = M__ d__ · drills due: __ · one thing to do differently: __
```

### My reflections

(Add newest at the top.)

---

## Curriculum retrospective (week 26)

- What would I tell myself on day 1?
- Which modules need a second pass, and which drills stay in my evergreen rotation forever?
- What will I build next?

---

## Extra projects

See [projects/](projects/README.md). Log one row per project; the *design question* column is the one thing you got wrong or changed your mind about.

| # | Project | Started | Finished | Biggest design question / mistake |
|---|---|---|---|---|
| 01 | [`bitforge`](projects/01-bitforge.md) | | | |
| 02 | [`minivm`](projects/02-minivm.md) | | | |
| 03 | [`jsonlite`](projects/03-jsonlite.md) | | | |
| 04 | [`sudoku-lab`](projects/04-sudoku-lab.md) | | | |
| 05 | [`exprkit`](projects/05-exprkit.md) | | | |
| 06 | [`tomlite`](projects/06-tomlite.md) | | | |
| 07 | [`graphlab`](projects/07-graphlab.md) | | | |
| 08 | [`mdlite`](projects/08-mdlite.md) | | | |
| 09 | [`diffy`](projects/09-diffy.md) | | | |
| 10 | [`searchlite`](projects/10-searchlite.md) | | | |
| 11 | [`ecs-lite`](projects/11-ecs-lite.md) | | | |
| 12 | [`linalg`](projects/12-linalg.md) | | | |
| 13 | [`lexkit`](projects/13-lexkit.md) | | | |
| 14 | [`plugin-bus`](projects/14-plugin-bus.md) | | | |
| 15 | [`csvstream`](projects/15-csvstream.md) | | | |
| 16 | [`textbuf`](projects/16-textbuf.md) | | | |
| 17 | [`domtree`](projects/17-domtree.md) | | | |
| 18 | [`avlmap`](projects/18-avlmap.md) | | | |
| 19 | [`chatd`](projects/19-chatd.md) | | | |
| 20 | [`lockfree`](projects/20-lockfree.md) | | | |
| 21 | [`mapreduce`](projects/21-mapreduce.md) | | | |
| 22 | [`asynclib`](projects/22-asynclib.md) | | | |
| 23 | [`slabby`](projects/23-slabby.md) | | | |
| 24 | [`ilist`](projects/24-ilist.md) | | | |
| 25 | [`macrolab`](projects/25-macrolab.md) | | | |
| 26 | [`unitsafe`](projects/26-unitsafe.md) | | | |
| 27 | [`ffi-bridge`](projects/27-ffi-bridge.md) | | | |
| 28 | [`rex`](projects/28-rex.md) | | | |
| 29 | [`lsmlite`](projects/29-lsmlite.md) | | | |
| 30 | [`gitlet`](projects/30-gitlet.md) | | | |
| 31 | [`raytrace`](projects/31-raytrace.md) | | | |
| 32 | [`dnsq`](projects/32-dnsq.md) | | | |
| 33 | [`sshell`](projects/33-sshell.md) | | | |
