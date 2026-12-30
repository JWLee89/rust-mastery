# Design: idiomatic Rust and design patterns

Read these **after** building a project from [projects/](../projects/README.md) (or a module's own project).
Each document takes one design idea or classic pattern and shows how it is really done in Rust, which is
often different from the object-oriented version: enums, traits, ownership, typestate, closures, RAII,
indices and channels do the work that inheritance and mutable shared objects do elsewhere.

## How each document is laid out

1. **The problem**: a concrete scenario.
2. **The tempting-but-wrong version**: what you would write coming from another language, and exactly why it hurts in Rust.
3. **The idiomatic Rust version**: complete code that compiles, with the reasoning in comments.
4. **Why this works in Rust**: the language mechanics behind it.
5. **Variants and trade-offs**, including when *not* to use the pattern.
6. **Seen in the standard library**.
7. **Apply it**: exercises that send you back into specific projects to refactor.
8. **Checklist**: questions to ask of your own code.

All code blocks were compiled with edition 2024 (and the idiomatic ones were run through clippy). Blocks that
are meant to fail say so and give the error code. Timing numbers depend on your machine, so trust the
ordering, not the digits.

## Foundations: idiomatic design

| # | Document | Read after projects |
|---|---|---|
| 01 | [Newtype and "parse, don't validate"](01-newtype-and-parse-dont-validate.md) | 01, 03, 11, 12, 32 |
| 02 | [Function signatures: ownership, borrowing, who allocates](02-api-ergonomics-and-ownership.md) | 03, 08, 13, 15 |
| 03 | [Error design in layers](03-error-design-layers.md) | 06, 29, 30, 32, 33 |
| 04 | [Module boundaries and the public API surface](04-module-boundaries-and-visibility.md) | 06, 14, 26, 29 |

## Creational patterns

| # | Document | Read after projects |
|---|---|---|
| 05 | [Builder and the typestate builder](05-builder-and-typestate-builder.md) | 26, 29, 33 |
| 06 | [RAII guards and scope-based cleanup](06-raii-guards-and-scope-cleanup.md) | 17, 19, 23, 24, 29 |
| 07 | [Factories, registries and dependency injection](07-factories-registries-and-dependency-injection.md) | 14, 22, 32 |
| 08 | [Interning, flyweights and handles](08-interning-flyweight-and-handles.md) | 11, 13, 16, 17, 23 |

## Behavioural patterns

| # | Document | Read after projects |
|---|---|---|
| 09 | [Strategy: trait, trait object, closure or enum?](09-strategy-trait-closure-or-enum.md) | 07, 14, 31 |
| 10 | [State machines: enum, typestate or `Box<dyn State>`?](10-state-machines-enum-vs-typestate.md) | 02, 19, 26, 33 |
| 11 | [Command: undo, redo, macros and replay](11-command-undo-and-history.md) | 02, 16, 33 |
| 12 | [Observer: events, channels and listener lists](12-observer-events-and-channels.md) | 14, 17, 19, 22 |
| 13 | [The Iterator pattern and adapters](13-iterator-pattern-and-adapters.md) | 08, 15, 18 |

## Structural patterns and extensibility

| # | Document | Read after projects |
|---|---|---|
| 14 | [Visitor vs enum `match`, and the expression problem](14-visitor-vs-enum-match-and-expression-problem.md) | 05, 13, 28 |
| 15 | [Decorator, middleware and adapter](15-decorator-middleware-and-adapter.md) | 14, 19, 29 |
| 16 | [Extension traits and blanket impls](16-extension-traits-and-blanket-impls.md) | 08, 12, 14 |
| 17 | [Composite and recursive structures](17-composite-and-recursive-structures.md) | 03, 16, 17, 18 |
| 18 | [Facade and layered architecture](18-facade-and-layered-architecture.md) | 06, 19, 29, 30 |

## Concurrency, data layout and judgement

| # | Document | Read after projects |
|---|---|---|
| 19 | [Concurrency patterns](19-concurrency-patterns.md) | 19, 20, 21 |
| 20 | [Data-oriented design and ECS](20-data-oriented-design-and-ecs.md) | 11, 23, 31 |
| 21 | [Async design patterns](21-async-design-patterns.md) | 22 |
| 22 | [A catalogue of Rust anti-patterns](22-rust-anti-patterns-catalogue.md) | any |
| 23 | [Choosing abstractions: a decision guide](23-choosing-abstractions-decision-guide.md) | any, and revisit often |

## Suggested use

* After each project, read the one or two documents linked from its row above, then do their **Apply it**
  exercises on your own code. Refactoring your own project is where the pattern sticks.
* Start with 01–03 and 22–23 if you read nothing else: they change the most code per hour.
* When you are about to reach for `Box<dyn Trait>`, `Rc<RefCell<_>>` or `.clone()`, read 23 and 22 first.
