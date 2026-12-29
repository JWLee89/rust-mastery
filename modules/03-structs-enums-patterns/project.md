# Module 03 project — `crab-quest`: a text adventure engine

Build a small interactive-fiction game engine that runs in the terminal. It is the right size for this module because nearly every part of it is a data-modelling problem: rooms and items are structs, player commands are an enum parsed from text, the game itself is a state machine, and almost every lookup returns an `Option` or `Result`. You will write it by hand from the requirements below. No reference implementation is provided, which is deliberate.

```text
> look
You are in the Cellar. Damp stone walls. Exits: north, east.
You see: a rusty key, a lantern.
> take key
Taken: rusty key.
> go north
The door is locked.
> use key north
You unlock the door with the rusty key.
> go north
You are in the Hall. ...
```

## Setup

```sh
cargo new --bin crab-quest      # outside the curriculum workspace (or in your own repo)
```

Use the standard library only. Read input with `std::io::stdin().lines()`. Keep the engine (all logic) in `src/lib.rs` (or modules under it) and only the I/O loop in `src/main.rs`, so you can test everything without a terminal. Module 04 covers modules and testing in depth; one `lib.rs` with a `#[cfg(test)] mod tests` is enough here.

## Requirements

### R1 — World model (structs, enums, newtypes)

* `RoomId` and `ItemId` are newtypes (`struct RoomId(usize)` or `NonZeroU32`-based). Never pass a bare `usize` around for an id.
* `Room { name, description, exits, items }`. Store exits as a list of `(Direction, Exit)` pairs, where `Direction` is an enum (`North`, `South`, `East`, `West`, `Up`, `Down`) and `Exit` is an enum: `Open(RoomId)` or `Locked { to: RoomId, key: ItemId }`.
* `Item { name, description, kind }`, where `kind: ItemKind` is an enum such as `Key`, `Light`, `Treasure { points: u32 }`, `Food { heals: u32 }`.
* `World` owns all rooms and items (`Vec<Room>`, `Vec<Item>`, looked up by id). Lookups return `Option<&Room>` / `Option<&mut Room>`; never index blindly.
* Build the world in code with a `fn demo_world() -> World` containing at least 5 rooms, 6 items, 1 locked exit, and 1 dark room (description hidden without a lit `Light` item).

### R2 — Command language (parse, don't validate)

* `enum Command { Look, Go(Direction), Take(String), Drop(String), Use { item: String, target: Option<Direction> }, Inventory, Eat(String), Help, Quit }`.
* `fn parse(line: &str) -> Result<Command, ParseError>`. Command words are case-insensitive, and the aliases `n`/`s`/`e`/`w`/`u`/`d`, `i` (inventory), `l` (look) and `q` (quit) are accepted. Multi-word item names work (`take rusty key`).
* `enum ParseError { Empty, UnknownVerb(String), MissingObject(&'static str), UnknownDirection(String), TooManyWords }` gives precise errors that the REPL prints in a friendly way.
* Match on slices of words (`match words.as_slice() { ["go", dir] => .., ["take", rest @ ..] if !rest.is_empty() => .., .. }`).

### R3 — Game state machine

* `enum GameState { Playing, Won { score: u32 }, Dead { cause: String }, Quit }`, with the per-game data (current room, inventory, health, moves, score) in a `Game` struct.
* `fn step(&mut self, cmd: Command) -> Outcome` is the only way to advance the game. `Outcome` is an enum of everything the UI can print, for example `Moved(RoomId)`, `Blocked(Reason)`, `Took(ItemId)`, `NotHere(String)`, `Ate { healed: u32 }`, `Unlocked(Direction)`, `GameOver(GameState)`. It contains no formatted strings: rendering to text is a separate `fn render(&Outcome, &World) -> String`.
* Commands sent after the game has ended return a `GameOver` outcome and do not change any state. Handle this by matching on `(state, command)`, not by sprinkling `if self.over` checks through the code.
* Rules: health drops by 1 for every move made in a dark room without light, and reaching 0 means `Dead`. Picking up all `Treasure` and returning to the start room means `Won { score }`.

### R4 — Option & Result discipline

* No `unwrap()` or `expect()` in library code, except `expect("invariant: ...")` where you can state why it cannot fail.
* Use combinators where they read better (`find`, `map`, `and_then`, `ok_or`, `as_deref`, `take`), `let-else` for early exits, and at least one let chain.
* Moving an item from a room to the inventory must not clone it: move it (`Vec::swap_remove`/`remove`, `Option::take`).

### R5 — Save format (recursive enum)

* Reuse the idea from exercise 15: a `Value` enum (`Null`, `Bool`, `Number`, `String`, `Array`, `Object`) and `fn to_value(&Game) -> Value` that captures the current room, inventory, health, moves and which items are where.
* `save` writes `value.pretty()` to a file (`std::fs::write`). Loading (parsing JSON) is a stretch goal.

## Milestones

| # | when (README day plan) | deliverable |
|---|---|---|
| M1 | day 5 | World model + `demo_world()`, with tests showing lookups return `None` for bad ids and the locked exit is represented as data |
| M2 | day 6 | `parse` with full tests (each `ParseError` variant at least once, plus aliases, case, and multi-word items) |
| M3 | day 7 | `Game::step` + `render`, playable through `main.rs`, with tests for move, take/drop, locked door, and dark room damage |
| M4 | day 8 | win/death/quit states, `save`, clippy clean with `-D warnings`, and a scripted full-game test |

## Acceptance criteria

* [ ] `cargo test` passes, with at least 25 tests in total.
* [ ] `cargo clippy --all-targets -- -D warnings` is clean, and so is `cargo clippy -- -W clippy::pedantic` (or each remaining lint has a justified `#[allow]`).
* [ ] A test feeds a scripted list of commands (`["take lantern", "n", "take coin", ...]`) through `parse` and `step` and asserts the final `GameState::Won { score }`.
* [ ] After `GameOver`, any further command returns the same `GameOver` and changes no state (tested).
* [ ] No `_ =>` arm in any `match` on `Command`, `GameState` or `Exit`. Adding a variant to any of them should cause compile errors at every place that has to handle it (try it).
* [ ] There is no `bool` + `Option` combination that could describe an impossible state. For example, the type system should make "dead with health > 0" or "won while playing" impossible.
* [ ] `size_of::<Option<RoomId>>() == size_of::<RoomId>()` if you used a `NonZero` id, asserted in a test.
* [ ] The code contains no `.clone()` of an `Item` or `Room`.

## Stretch goals

1. **Load games.** Write a tiny recursive-descent JSON parser into your `Value`, using the same structure as exercise 18 but over characters. Then `load` a saved game and check that a save→load round trip reproduces the same `Game`.
2. **Scripting.** Add `Exit::Conditional { to, requires: Condition }`, where `enum Condition { Has(ItemId), Not(Box<Condition>), All(Vec<Condition>) }` is a recursive enum evaluated against the game state.
3. **Undo.** Keep a history of `Game` snapshots, or better, a list of inverse actions (`enum Undo { MoveBack(RoomId), PutBack { item, room } }`).
4. **Typed outcomes for i18n.** Write a second `render_xx` (any language) without touching the engine. This is your proof that `Outcome` contains no strings.
5. **Layout audit.** Print `size_of` for `Command`, `Outcome`, `GameState`, `Exit`. Box any variant that triggers `clippy::large_enum_variant` and explain the trade-off in a comment.
