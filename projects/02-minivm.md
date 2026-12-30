# Project 02 — `minivm`: a stack-based bytecode VM with a two-pass assembler

You will build a small virtual machine that executes a compact byte-encoded instruction set, an assembler that turns
text with labels into those bytes, and a disassembler that turns them back. Along the way the same
`enum Instr` is used in three directions (encode, decode, execute) and the compiler checks that you handled every
case in all three. This is the best early vehicle for enums-with-data, exhaustive `match`, `Result`-based errors, and the
question "who owns the program and who owns the machine state?".

**Difficulty:** ★★★. **Time:** 10-14 hours.
**Prerequisites:** [Module 01 — basics](../modules/01-basics/README.md),
[Module 02 — ownership and borrowing](../modules/02-ownership-borrowing/README.md),
[Module 03 — structs, enums, patterns](../modules/03-structs-enums-patterns/README.md).
[Module 04 — errors, modules, testing](../modules/04-errors-modules-testing/README.md) is useful: you can read ahead on
`std::error::Error` and `From` when you reach M2.

## What you will learn

| Rust concept | Where it bites in this project | The question you must be able to answer afterward |
|---|---|---|
| Enums with data | `Instr::Push(i32)`, `Jmp(u16)`, `Add` share one type but different sizes | How big is `Instr`, who decides, and what is a "niche"? |
| Exhaustive `match` | encode, `encoded_len`, execute, and the disassembly formatter all `match` on `Instr` (`decode` matches on a *byte*, so the compiler will not flag it) | What did the compiler force you to do when you added an opcode, and why is `_ =>` the enemy here? |
| `Result` and `?` | Decoding can fail at every byte; the VM can fail at every step | Where does `?` return, and which conversion runs when error types differ? |
| Slices and bounds | Reading a 4-byte operand from `&[u8]` at an offset | Why is `slice.get(a..b)` safe where `slice[a..b]` panics, and what does `Option` push you to handle? |
| Byte-level conversions | `i32 <-> [u8; 4]`, `u16 <-> [u8; 2]`, little endian | Why is `&[u8]` to `[u8; 4]` a `TryFrom`, not an `as`? |
| Ownership of program vs state | `Program` owns bytes; `Vm<'p>` borrows them | What does the lifetime parameter on `Vm` say, and what does it prevent? |
| Borrowing within `&mut self` | `self.stack.last()` held across `self.push(..)` | Why does the borrow checker reject it, and what code shape avoids the problem rather than silencing it? |
| State machines | `Running -> Halted | Faulted`, `step()` vs `run()` | What invariant does the VM keep after an error? |
| Borrowed data in a pass | Label table `HashMap<&str, u16>` points into the source text | Why can the table not outlive the source `String`? |
| `impl Display` / `Error` | VM and assembler errors with positions | What must a type implement to be a `Box<dyn Error>`? |

## Ground rules

1. **No `unwrap`/`expect`/`panic!`/indexing-that-can-panic in `src/` outside `main.rs` and tests.** A malformed binary must produce an `Err`, never a panic. (A hostile `.bin` is the test.)
2. **No `as` for operand decoding.** Use `from_le_bytes`/`to_le_bytes`, `TryFrom`. An `as` anywhere else needs a `// as:` comment saying why it cannot lose information.
3. **No wildcard `_ =>` arm in any `match` over `Instr` or `Opcode`.** List every variant. The point is that adding an instruction later breaks the build in exactly the places that need attention.
4. **No crates; `#![forbid(unsafe_code)]`.**
5. **Clippy `-D warnings`** clean at every milestone.
6. Write **Think first** answers in `DESIGN.md` before coding each milestone.

### Forbidden shortcuts (and why)

| Shortcut | Why it is off-limits |
|---|---|
| `#[repr(u8)] enum` plus `mem::transmute` from a byte | It makes invalid opcodes undefined behaviour. The learning is the *fallible* `u8 -> Opcode` conversion (`TryFrom<u8>`). |
| `Vec<Box<dyn Fn(&mut Vm)>>` as "the instruction set" | Hides the data model. Trait objects are Module 06; here you must feel an enum's exhaustiveness. |
| `slice.try_into().unwrap()` after a length check | It is a panic path you promised not to have, and the length check and the conversion can drift apart. Propagate the error or make the check *be* the conversion (see Lab 3). |
| `split_whitespace` on the whole source in the assembler | Loses line numbers. Parse line by line with `lines().enumerate()` so every error has a position. |
| `HashMap<String, u16>` for labels in the first version | It allocates a `String` per label to dodge the lifetime question. Use `HashMap<&'s str, u16>` first; compare later (Think first, M4). |
| `std::process::exit` inside library code | Errors are values in the library; only `main` chooses exit codes. |

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — how big is an enum with data? (before M1)

```rust
use std::mem::size_of;
#[allow(dead_code)] enum Op { Push(i32), Add, Jmp(u16) }
#[allow(dead_code)] enum Unit { A, B, C }
fn main() {
    println!("{} {} {}", size_of::<Op>(), size_of::<Unit>(), size_of::<Option<Unit>>());
    println!("{} {}", size_of::<Box<i32>>(), size_of::<Option<Box<i32>>>());
    println!("{}", size_of::<Option<u32>>());
}
```

**Predict:** all six numbers. Hint: where would the tag byte live, and what alignment does `i32` impose?
**Run it.** On current rustc (x86-64/aarch64): `8 1 1`, `8 8`, `8`.
**Explain:** an enum is a tag plus room for its largest payload, padded to alignment (4 + 4 here). `Option<Unit>` is 1 byte because
the compiler reuses an invalid tag value as `None` (a *niche*); `Option<Box<_>>` is pointer-sized because a box is never null.
None of these sizes is guaranteed by the language. Your *encoded* size (1 + operand bytes) is a different thing from `size_of::<Instr>()`; write down why they need not match.

### Lab 2 — the compiler counts your cases (broken on purpose; before M1)

```rust
enum Op { Push(i32), Add, Halt }
fn cost(op: &Op) -> u32 {
    match op {
        Op::Push(_) => 1,
        Op::Add => 2,
    }
}
fn main() { println!("{}", cost(&Op::Halt)); }
```

**Predict:** the error code and which variant it names.
**Run it.** `E0004` non-exhaustive patterns: ``&Op::Halt not covered``.
**Fix it two ways:** (a) add the arm; (b) add `_ => 0`. Now add a fourth variant `Op::Mul` to the enum and re-run each fixed version. Which one still compiles, and which one is the bug you will not notice for a month?
**Explain:** exhaustiveness is checked against the *type*, so a wildcard turns a compile-time guarantee into a silent default. That is why ground rule 3 exists.

### Lab 3 — slices are not arrays (broken on purpose; before M2)

```rust
fn main() {
    let bytes = [1u8, 0, 0, 0, 9];
    let n = i32::from_le_bytes(bytes[0..4]);
    println!("{n}");
}
```

**Predict:** the error code, and the two *types* the message compares.
**Run it.** `E0308` mismatched types: expected `[u8; 4]`, found `[u8]`.
**Fix it two ways, without `unwrap`:** one using `<[u8; 4]>::try_from(&bytes[0..4])` (what is its error type?) and one using `slice::first_chunk::<4>()` (what does it return when the slice is short?). Then check by hand what each does on a 3-byte slice.
**Explain:** the length of an array is part of its type; a slice's length is a runtime value. Converting from the second to the first is therefore *fallible*, and Rust makes that visible as `Result`/`Option` rather than a cast.

### Lab 4 — who owns the program? (broken on purpose; before M3)

```rust
struct Vm { program: Vec<u8>, pc: usize }
fn main() {
    let prog = vec![1u8, 2, 3];
    let vm = Vm { program: prog, pc: 0 };
    println!("{} {}", prog.len(), vm.pc);
}
```

**Predict:** the error code and which line it blames.
**Run it.** `E0382` borrow of moved value `prog`.
**Fix it two ways:** (a) keep the `Vec` inside `Vm` and read it through `vm.program.len()`; (b) change the field to `&'p [u8]` with `struct Vm<'p>`. Try writing (b) without the `'p`; you should see `E0106`.
**Explain:** ownership transfer versus a loan. Write three sentences in `DESIGN.md`: what (a) lets you do that (b) does not (hint: think of loading a new program into a running VM, or sending the VM to another thread), and what (b) lets you do that (a) does not (hint: run ten VMs over one program, or never copy a megabyte of code).

### Lab 5 — `get` versus indexing (before M2)

```rust
fn main() {
    let a = [1u8, 2, 3, 4];
    println!("{:?}", a.get(2..10));
    println!("{:?}", a.get(4..));
    println!("{:?}", a.get(5..));
    println!("{:?}", a.get(3..2));
    println!("{:?}", usize::MAX.checked_add(4));
    let i = a.len() + 1;
    println!("{}", a[i]);
}
```

**Predict:** all lines, including how the last line ends.
**Run it.** `None`, `Some([])`, `None`, `None`, `None`, then a panic `index out of bounds: the len is 4 but the index is 5`.
**Explain:** note `a.get(4..)` is an empty slice, not an error; `a.get(5..)` is. Also note that `at + 4` can itself overflow: a hostile
program can contain an address near `usize::MAX`. Decide, for every offset computation in the decoder, whether plain `+` is safe, and write the argument down.

## Requirements

**R1 — the instruction set.** The machine has an operand stack of `i32`, 16 memory slots (`i32`, initially 0), a call stack of return addresses (max depth 256), a program counter `pc` that is a **byte offset** into the code, and a fuel counter.

| Opcode | Mnemonic | Operand | Effect |
|---|---|---|---|
| `0x00` | `halt` | | stop successfully |
| `0x01` | `push` | `i32` (LE, 4 bytes) | push |
| `0x02` | `pop` | | discard top |
| `0x03` | `dup` | | `a -> a a` |
| `0x04` | `swap` | | `a b -> b a` |
| `0x05` | `over` | | `a b -> a b a` |
| `0x10` `0x11` `0x12` | `add` `sub` `mul` | | `a b -> a op b`; two's-complement **wrapping** |
| `0x13` `0x14` | `div` `rem` | | truncating; error on `b == 0` and on `i32::MIN / -1` |
| `0x15` | `neg` | | wrapping negate |
| `0x20` `0x21` `0x22` | `eq` `lt` `gt` | | push `1` or `0` |
| `0x23` | `not` | | `0 -> 1`, nonzero `-> 0` |
| `0x30` `0x31` | `load` `store` | `u8` slot | slot must be `< 16` |
| `0x40` | `jmp` | `u16` absolute byte address | |
| `0x41` `0x42` | `jz` `jnz` | `u16` | pops the condition |
| `0x43` `0x44` | `call` `ret` | `u16` / none | `call` pushes the address after the instruction on the call stack; `ret` pops it |
| `0x50` | `print` | | pop and append to the output buffer |

**R2 — binary image.** `"MVM1"` (4 bytes), code length as `u32` little endian, then the code. Loading must reject: wrong magic, truncated header, declared length not equal to the bytes that follow, and length over 65 535. `Program::to_image` is infallible, so the 65 535 limit must be an invariant of `Program` (only `assemble` and `from_image` construct one); decide how you convert `len()` to `u32` without `unwrap` and justify it per ground rule 2. `decode` does **not** validate operand ranges (a `load 16` byte pair decodes fine); `BadSlot` is raised by the VM at run time. `decode` with `at` past the end of the code must also return an `Err` (give `DecodeError` a variant for it); `TruncatedOperand`/`BadOpcode` report the `pc` of the opcode byte.

**R3 — execution semantics and errors.** `VmError` (an enum, implements `Display` and `std::error::Error`) has at least: `StackUnderflow { pc, needed, had }`, `DivideByZero { pc }`, `DivideOverflow { pc }`, `BadOpcode { pc, byte }`, `TruncatedOperand { pc }`, `JumpOutOfRange { pc, target }`, `BadSlot { pc, slot }`, `CallStackOverflow { pc }`, `EmptyCallStack { pc }`, `OutOfFuel { steps }`, `StackOverflow { pc }` (operand stack limit: pick one, e.g. 1024, document it), and `PcOutOfRange { pc }` (running off the end of the code without `halt`). `BadOpcode` and `TruncatedOperand` may be produced by a `DecodeError` that you convert with `From`. Jump targets (`jmp`/`jz`/`jnz`/`call`) are checked when the jump is *taken*: a target greater than the code length is `JumpOutOfRange`; a target equal to the code length is legal (a label after the last instruction assembles to exactly that address) and the following `step` reports `PcOutOfRange`. `run(fuel)` counts every executed step including `halt`: it returns `Ok(steps)` if `halt` is reached within `fuel` steps and `OutOfFuel { steps: fuel }` otherwise (so `l: jmp l` with fuel 7 gives `steps: 7`, and a two-instruction program ending in `halt` needs fuel 2). After any error the VM refuses to run further (`step` returns the same error again or a dedicated `AlreadyFaulted`; pick one and document why).

**R4 — assembler.** Line-oriented text; `;` starts a comment; an optional `label:` precedes an instruction or stands alone; mnemonics are case-insensitive; operands are decimal, `0x` hex, or negative decimal for `push`; jump/call operands are label names. Two passes: pass 1 records label addresses (needs instruction sizes, not bytes); pass 2 emits bytes and resolves labels, so forward references work. Labels are case-sensitive; a label name is any non-empty run of characters other than whitespace, `:` and `;`. `BadNumber` means the text is not an integer at all (including one too large for any machine integer); `OperandOutOfRange` means it parses but does not fit (`push 0x80000000`, `load 16`, `load 300`, `load -1`). Errors carry the 1-based line number (`ProgramTooLarge` carries the line of the instruction that crosses 65 535 bytes): `UnknownMnemonic`, `MissingOperand`, `UnexpectedOperand`, `BadNumber`, `DuplicateLabel`, `UndefinedLabel`, `OperandOutOfRange`, `ProgramTooLarge`.

**R5 — disassembler.** `disassemble(&[u8])` returns a listing with hex addresses. `--asm` mode emits **reassemblable** source with synthesized labels (`L0014:`, four lowercase hex digits) at jump targets, including a target equal to the code length (a label after the last instruction must be emitted on its own line at the end, or the property fails for programs such as `jmp end` / `end:`). Property: for every program `p` that assembles, `assemble(disassemble_asm(assemble(p))) == assemble(p)`.

**R6 — CLI.**

```text
minivm asm   prog.asm -o prog.bin
minivm run   prog.bin [--fuel N] [--trace]       default fuel 1_000_000
minivm dis   prog.bin [--asm]
minivm exec  prog.asm [--fuel N] [--trace]       assemble in memory, then run
```

Exit 0 on success; 1 on assembler/VM/IO error (message on stderr); 2 on bad usage. Example (`countdown.asm`):

```text
        push 3
loop:   dup
        jz done
        dup
        print
        push 1
        sub
        jmp loop
done:   halt
```

```text
$ minivm exec countdown.asm
3
2
1
$ minivm asm countdown.asm -o countdown.bin && xxd countdown.bin
00000000: 4d56 4d31 1500 0000 0103 0000 0003 4114  MVM1..........A.
00000010: 0003 5001 0100 0000 1140 0500 00         ..P......@...
$ minivm dis countdown.bin
0000  push 3
0005  dup
0006  jz 0x0014
0009  dup
000a  print
000b  push 1
0010  sub
0011  jmp 0x0005
0014  halt
$ minivm exec countdown.asm --trace | head -3
0000 push 3          []
0005 dup             [3]
0006 jz 0x0014       [3, 3]
```

`--trace` prints to **stdout** (the example pipes it) one line per step *before* executing it: the address as 4 hex digits, a space, the instruction padded to 15 columns plus a space, then the stack bottom-to-top as `{:?}` of the `Vec`. Piping into `head` closes the pipe early; `println!` panics on a broken pipe, so in `main` use `writeln!` and stop quietly on `Err` instead.

A second reference program (`fact.asm`, prints `120`) uses memory slots: `push 5 / store 0 / push 1 / store 1 / again: load 0 / jz end / load 1 / load 0 / mul / store 1 / load 0 / push 1 / sub / store 0 / jmp again / end: load 1 / print / halt` (assembles to 43 bytes of code, so a 51-byte image).

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | `Instr`, `Opcode: TryFrom<u8>`, `encode`, `decode` | Round trip for every instruction; every byte value 0..=255 decodes or errors without panic |
| M2 | Image load/save, `Program` (R2), error enum with `Display` | Hostile-header tests pass; messages are readable |
| M3 | `Vm`: `step`, `run`, fuel, all of R1/R3 | `countdown` and `fact` programs produce expected output; each `VmError` has a test that triggers it |
| M4 | Two-pass assembler (R4) | Forward and backward labels work; every `AsmError` has a test with its line number |
| M5 | Disassembler + round-trip property (R5) | Round trip holds for the two reference programs and 1 000 generated programs |
| M6 | CLI, `--trace`, `DESIGN.md` (R6) | Example session reproduces; fuzz-style test feeds random bytes to `run` and never panics |

**Think first / Checkpoint, per milestone.**

- **M1.** *Think first:* `Instr` carries data, `Opcode` does not. Should both exist? What is the type of "the byte that identifies the instruction" and which direction of conversion can fail? *Checkpoint:* what does the compiler tell you when you add `Instr::Nop`, and why does it tell you in exactly the places that `match` on `Instr` (encode, `encoded_len`, execute, formatting) but not in `decode`, which matches on a `u8`? Which test catches a forgotten `decode` arm?
- **M2.** *Think first:* what is the type of a function that reads an `i32` at an offset and also tells the caller where the next instruction begins? Which errors can it produce? *Checkpoint:* explain why `decode` returns `(Instr, usize)` and not just `Instr`.
- **M3.** *Think first:* the VM struct: which fields, which lifetimes, which are `Copy`? Who owns the output buffer? What is the type of `step` and what does each result mean? *Checkpoint:* show the line where you first hit E0502 (or explain how you avoided it) and say what the borrow checker was protecting.
- **M4.** *Think first:* what does pass 1 return, and what does it borrow from? Draw the lifetimes: `source: &'s str` flows into which values? Could pass 1 avoid computing byte sizes by assembling twice? *Checkpoint:* why would returning the label table from a function that built `source` locally fail (E0515), and what are the two ways out?
- **M5.** *Think first:* how do you find jump targets before printing (one pass or two)? What collection gives sorted unique addresses? *Checkpoint:* what property would break if `decode` and `encode` disagreed about a jump's operand width?
- **M6.** *Think first:* which `Result` flows to `main`, and how do three different error types become one exit path (`Box<dyn Error>`, or your own `enum CliError` with `From` impls: trade-offs)? *Checkpoint:* where in the CLI does an `io::Error` become a message?

## Implementation guidance

### Suggested layout (signatures only)

```rust
// src/isa.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instr { Push(i32), Pop, Dup, Add, Load(u8), Store(u8), Jmp(u16), Jz(u16), Call(u16), Ret, Print, Halt /* ... all of R1 */ }
pub fn encode(instr: &Instr, out: &mut Vec<u8>);
pub fn decode(code: &[u8], at: usize) -> Result<(Instr, usize), DecodeError>;
impl Instr { pub fn encoded_len(&self) -> usize; }

// src/vm.rs
pub enum Step { Continue, Halted }
pub struct Vm<'p> { code: &'p [u8], pc: usize, stack: Vec<i32>, frames: Vec<usize>, mem: [i32; 16], out: Vec<i32> }
impl<'p> Vm<'p> {
    pub fn new(code: &'p [u8]) -> Vm<'p>;
    pub fn step(&mut self) -> Result<Step, VmError>;
    pub fn run(&mut self, fuel: u64) -> Result<u64, VmError>;   // steps executed
    pub fn output(&self) -> &[i32];
}

// src/image.rs
pub struct Program { bytes: Vec<u8> }
impl Program {
    pub fn from_image(image: &[u8]) -> Result<Program, DecodeError>;
    pub fn to_image(&self) -> Vec<u8>;
    pub fn code(&self) -> &[u8];
}

// src/asm.rs
pub fn assemble(source: &str) -> Result<Program, AsmError>;
struct Line<'s> { number: usize, label: Option<&'s str>, mnemonic: Option<&'s str>, operand: Option<&'s str> }
fn first_pass<'s>(source: &'s str) -> Result<(Vec<Line<'s>>, HashMap<&'s str, u16>), AsmError>;
```

### Decisions to make and justify

1. **Decode every step or pre-decode into `Vec<Instr>`?** Decoding from bytes each step keeps one source of truth and makes jumps byte addresses (the real-machine way) but re-does work and can fail mid-run. Pre-decoding makes `step` infallible on decode and jumps indices, but then what *is* the binary format for? Pick decode-per-step for v1 and note when you would switch.
2. **Where do the stack-underflow checks live?** At every opcode (repetition and drift), or in two helpers `pop1`/`pop2` that return `Result`? What error value do they need to know about the current instruction?
3. **One `Instr` enum or `Instr` + `Opcode`?** The second lets you convert `u8 -> Opcode` (fallible) separately from reading operands. Count how many `match`es each design needs and which one encodes the invariants better.
4. **Arithmetic overflow policy.** The spec says wrapping `add/sub/mul` and checked `div`. Imagine the opposite for `add`: what new error variant, and what does the VM user now have to handle?
5. **What is `Vm::step` after a fault?** Poisoned flag, an enum `State`, or a type-state where `run(self) -> Result<Finished, Faulted>` consumes the VM? Weigh debuggability (`--trace` after a fault) against making illegal states unrepresentable.
6. **Error type for the CLI.** One crate-wide `Error` enum with `From` impls, or per-module errors converted at the edge?

### Compiler errors you WILL hit

| Error | Why the compiler is right | Shape of the fix |
|---|---|---|
| `E0004` non-exhaustive patterns | A new variant exists; some `match` does not know | Add the arm with real behaviour. Do not add `_`. |
| `E0106` missing lifetime specifier on `struct Vm { code: &[u8] }` | A struct holding a reference must say how long the referent lives | `struct Vm<'p>` and `&'p [u8]`; `impl<'p> Vm<'p>` |
| `E0502` cannot borrow `*self` as mutable because it is also borrowed as immutable | `let top = self.stack.last()` borrows a field through `&self.stack`, then `self.push(..)` needs all of `*self` mutably while `top` is still used | Copy the `i32` out before calling (`let top = *...`), or restructure so the helper takes `&mut Vec<i32>` rather than `&mut self` |
| `E0308` expected `[u8; 4]`, found `[u8]` (or `&[u8]` if you drop the index) | Array length is in the type | `TryFrom`/`first_chunk` and handle the `None`/`Err` |
| `E0277` `?` couldn't convert the error to `VmError` | `?` calls `From::from`; no `impl From<DecodeError> for VmError` exists | Write the `impl From`, or `map_err` at that one call |
| `E0382` use of moved value (iterating `Vec<Line>` twice) | `for l in lines` consumes the vector | Iterate `&lines` in pass 2 |
| `E0515` cannot return value referencing local variable | Label table borrows from a `String` created in the function | Take `&'s str` as a parameter instead of reading the file inside |
| `E0277` `VmError` doesn't implement `std::fmt::Display` (when you write `impl Error for VmError {}`) | `Error` requires `Debug + Display` | `#[derive(Debug)]` and an explicit `impl Display` |
| `E0384`/`E0596` for `pc`, `stack` | Bindings and `&self` are read-only | `&mut self` on `step`; keep `pc` a field, not a local |

<details><summary>Hint 1: M1 decode shape (nudge)</summary>

`decode` has three jobs in order: read the opcode byte (what if `at` is past the end?), decide how many operand bytes that opcode needs, read exactly those bytes (what if fewer remain?). Which of those jobs belongs in `TryFrom<u8>` and which in `decode`? If you find yourself writing the same "get n bytes at offset" logic more than twice, give it a name and a signature that returns `Result<&[u8], _>`.
</details>

<details><summary>Hint 2: operand reading (concept pointer)</summary>

You need a helper `fn operand<const N: usize>(code: &[u8], at: usize) -> Result<[u8; N], DecodeError>` (a const generic: you can use one before Module 06 explains it; read it as "N is a number chosen by the caller"). Look at `<[u8]>::get`, `first_chunk`, and `split_at_checked`; any of them lets the *length check and the conversion be the same operation*. Remember `at + N` can overflow `usize` on a hostile input; which of those methods avoids the addition?
</details>

<details><summary>Hint 3: the VM loop and borrowck (concept pointer)</summary>

Make `step` do: decode at `self.pc` into a local `Instr` (it is `Copy`, so no borrow survives), compute `next = self.pc + len`, `match instr { ... }` mutating `self.stack`/`self.mem`/`next`, then assign `self.pc = next`. Because `Instr` is a plain value rather than a reference into `self.code`, the borrow of the code ends before you mutate anything else. Ask yourself what would be different if `decode` returned `&Instr` pointing into the program.
</details>

<details><summary>Hint 4: two-pass assembler (shape of solution)</summary>

Pass 1: for each `(index, text)` of `source.lines().enumerate()`, strip the comment, peel an optional `label:` prefix, then split the rest into mnemonic and operand. Push a `Line` (borrowing slices of `text`), and advance a running address by the instruction's *encoded length*, which you can look up from the mnemonic alone, with no operand parsing. Insert the label (error on duplicates). Pass 2: loop over the `Line`s again; parse operands now (labels are all known), build `Instr`, call your own `encode`. Passing the pass-1 products by reference avoids moving them.
</details>

## Acceptance criteria

- `cargo test` passes; `cargo clippy --all-targets -- -D warnings` clean; `cargo fmt --check` clean.
- Unit tests: encode/decode for every instruction including `push i32::MIN` and `push -1`; every `VmError` variant triggered; `div` by zero and `i32::MIN / -1`; call depth 257; `jz` taken and not taken; wrapping `add` at `i32::MAX`; `load 16` rejected at assemble time **and** at run time (hostile binary).
- Assembler tests: forward label, backward label, label on its own line, two labels at one address, duplicate label, undefined label, `push 0x80000000` (out of range for `i32`; decide and document whether `0xFFFFFFFF` means `-1`), program of exactly 65 535 bytes passes, 65 536 fails.
- Round-trip: `decode_all(encode_all(v)) == v` for generated instruction lists (hand-written PRNG).
- No-panic test: 10 000 random byte strings of random length run through `Program::from_image` + `Vm::run` with small fuel produce `Ok` or `Err`, never a panic. Random bytes almost never start with `MVM1`, so also run random *code* bytes through a correctly built header (and `Vm::new` directly), or the VM is barely exercised.
- `grep -nE "unwrap\(|expect\(|_ =>" src/` outside tests/main finds nothing relevant to `Instr` matches.
- Infinite loop `l: jmp l` stops with `OutOfFuel { steps: N }` for the fuel you pass.
- Stack depth is bounded (decide the limit, document it, test `push`-in-a-loop hits `StackOverflow` before memory exhaustion; give `run` enough fuel to reach your limit).

## Reflection (write in DESIGN.md)

1. `Vm<'p>` borrows its code. Describe a program that compiles with `Vec<u8>` ownership but not with `&'p [u8]`, and one for the reverse. Which did you pick and why?
2. In Lab 2, what is the observable difference between fixing E0004 with the missing arm versus `_ => 0` after a new variant is added? Which phase of development catches each?
3. What does `?` do, step by step, in `let (i, next) = decode(self.code, self.pc)?;` inside a function returning `Result<Step, VmError>`? What must exist for it to compile?
4. Why is `Instr` `Copy`, and what would change in `step` if it held a `String` or a `Vec` operand and was only `Clone`?
5. What would break if `jmp` operands were `usize` instead of `u16`? Consider encoding, the image format, and what `as` would then be tempting.
6. `HashMap<&str, u16>` versus `HashMap<String, u16>`: state exactly which allocations you save, which flexibility you lose, and which compiler error told you about the lifetime relationship.
7. How would you write the dispatch loop in C (a `switch` on a `uint8_t` and `memcpy` for operands), and which of its failure modes (read past the buffer, unhandled opcode, signed overflow, misaligned read) does your Rust version make impossible or explicit? Which ones are still possible and why?

## Stretch goals

1. **Labels as a type-state**: `Unresolved(&str)` / `Resolved(u16)` in a generic `Instr<A>`, mapping pass 1 into pass 2 without `Option`. Concept: generics carrying a phase (Module 06).
2. **Pre-decoding and a speed comparison**: decode into `Vec<Instr>` once, jump by index, and measure both loops on a tight counter loop of 100 million steps. Concept: what `match` on a tag compiles to; first contact with benchmarking ([Module 13](../modules/13-performance-engineering/README.md)).
3. **A tiny compiler front end**: compile `a = b + c * 2;` statements to your assembly. Concept: reusing your `Instr` as an IR; once you have it, add `while` loops.
4. **Trait-based host calls**: `trait Host { fn print(&mut self, v: i32); }` and `Vm::run<H: Host>(.., host: &mut H)`, with a test host that records. Concept: static dispatch versus `&mut dyn Host` and what each costs (Module 06).
5. **Threads**: run N independent `Vm`s on one `&'static [u8]` / `Arc<[u8]>` program in parallel. Concept: why a `Vm<'p>` can only cross into `thread::spawn` if `'p` is `'static` (hence `Arc` or scoped threads; preview of [Module 09](../modules/09-concurrency/README.md)).
6. **Macros**: generate the opcode table, mnemonic table, and `Display` from one `macro_rules!` list so they cannot drift. Concept: declarative macros (preview of [Module 12](../modules/12-macros-and-advanced-types/README.md)).

## Further reading

- The Rust Book: ch. 6 (enums and `match`), ch. 9 (error handling), ch. 10.3 (lifetimes), and the chapter titled "Patterns and Matching".
- The Rust Reference: "Enumerations", "Match expressions", "Type layout" (what is and is not guaranteed about enum size).
- std docs: `slice::first_chunk`, `slice::split_at_checked`, `i32::from_le_bytes`, `TryFrom<&[T]> for [T; N]`, `std::error::Error`.
- Crafting Interpreters (Nystrom), Part III "A Bytecode Virtual Machine": chapters 14-15 (chunks, a VM) for the design vocabulary, in C.
- The Rustonomicon, "Data Layout" (read the introduction only, for what `repr(Rust)` leaves unspecified).
