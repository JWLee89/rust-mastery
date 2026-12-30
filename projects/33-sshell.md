# Project 33 — `sshell`: a Unix shell, and what it teaches about owning file descriptors

Build a small POSIX-flavoured shell: a REPL, a tokenizer that understands quotes, escapes and `$VAR`; a parser that produces an enum AST of lists, `&&`/`||` chains, pipelines and redirections; an executor over `std::process::Command` with real pipes; builtins (`cd`, `exit`, `export`, `unset`, `pwd`, `echo`, `history`, `jobs`, `wait`); correct exit statuses (`$?`, 127, 126, 128+signal); background jobs; and, as a stretch, signal handling through a tiny hand-written `extern "C"` binding with a written safety contract.

Why this is a good vehicle: a shell is the program where **ownership of file descriptors is the whole job**. "Why does `cat` never exit?" is answered by "because you still hold the write end", which is exactly what Rust's move semantics and `Drop` make visible and checkable. It also needs a recursive-descent parser over an enum AST, trait objects for builtins, `OsString` correctness, and a test strategy for a program whose natural environment is a terminal.

**Platform:** macOS and Linux only (`std::os::unix`, `/bin/sh`-style utilities such as `cat`, `sort`, `sleep`, `ps`). Windows is out of scope.

**Difficulty:** ★★★★☆ (★★★★★ with signals)  **Estimated time:** 22–32 hours over 2–3 weeks  **Std only.** Rust 1.87+ for `std::io::pipe`.

**Prerequisites:** [02 ownership and borrowing](../modules/02-ownership-borrowing/README.md), [03 structs, enums, patterns](../modules/03-structs-enums-patterns/README.md), [04 errors, modules, testing](../modules/04-errors-modules-testing/README.md), [06 traits, generics](../modules/06-traits-generics/README.md), [08 smart pointers](../modules/08-smart-pointers-interior-mutability/README.md) (for `Drop`). For the stretch: [11 unsafe and internals](../modules/11-unsafe-and-internals/README.md) and [09 concurrency](../modules/09-concurrency/README.md) (atomics).

---

## What you will learn

| Rust concept | Where it bites in this project | Question you must answer afterward |
|---|---|---|
| Ownership of OS resources | Pipe ends, redirected files, `ChildStdout` moved into the next `Stdio` | Which handle does the parent still hold after `spawn`, and what happens to EOF if it is not dropped? |
| `Drop` and RAII | Closing fds exactly when the last owner goes away | In what order do your pipeline's handles drop, and does that order matter? |
| `Child`, `wait`, `try_wait`, `ExitStatus` | Foreground wait, background reaping, `$?` | What is a zombie, who creates it, and which call removes it? |
| `OsString`/`OsStr` | Arguments, env vars and file names are bytes on Unix | Why is `String` the wrong type for `argv`, and where *must* you still use `String`? |
| Enums as ASTs | `List`, `AndOr`, `Pipeline`, `Command`, `Redirect` | How does exhaustive `match` make "I added `||` but forgot the executor" a compile error? |
| Trait objects | `Box<dyn Builtin>` registry with I/O handed in as `&mut dyn Write` | Why do builtins take their streams as parameters instead of using `println!`? |
| Error design | Parse errors (incomplete vs invalid), spawn errors (127 vs 126), I/O errors | Which errors are *shell exit statuses* and which are *shell failures*? |
| Borrowing vs cloning state | A builtin in a pipeline stage must not change the parent's cwd | When is `Clone` the correct answer to the borrow checker, and what are you cloning *for*? |
| `unsafe extern "C"` (stretch) | Declaring `signal`/`kill` by hand | What contract does each `unsafe` call rely on, and what does `safe fn` in an `unsafe extern` block claim? |
| Testing non-interactive programs | `-c` mode, scripts on stdin, `CARGO_BIN_EXE_sshell` | What is different when stdin is not a TTY, and how does the program find out? |

---

## Ground rules

1. **No `sh -c` anywhere in the shell.** The shell must not delegate parsing or execution to another shell (tests may use `sh` as a *reference oracle* to compare outputs).
2. **No `unwrap`/`expect` on anything touched by user input or the OS** (spawn, wait, open, read). A panic in a shell is a lost session.
3. **No `std::process::Command::output()` or `status()` for pipeline stages** that are connected to each other (they wait, so you could never connect the next stage). Use `spawn`.
4. **No `clone()` of `Stdio`-like handles without naming why a second handle is semantically required** (`try_clone` = `dup`: shared file offset!).
5. **Arguments and paths stay `OsString`/`OsStr`/`PathBuf` end to end.** `to_string_lossy` is allowed only when printing for a human.
6. **No `libc` crate.** The stretch uses your own `extern` declarations.
7. `cargo clippy --all-targets -- -D warnings` clean. Any `unsafe` block has a `// SAFETY:` comment stating each precondition *and why it holds here*.

**Forbidden shortcuts (and why):**

- `str::split_whitespace()` / `shlex`-style splitting for the tokenizer. Quoting rules *are* the tokenizer; hand-roll with `char_indices`/`Peekable<Chars>` and a small state enum.
- `std::process::Stdio::inherit()` everywhere "to make output show up". It hides the capture/redirect design; tests must be able to capture a shell's output, so the executor writes to configurable streams.
- Spawning builtins as external programs (`/bin/echo`, `/usr/bin/cd` — which does nothing useful). `cd` must run in the shell process; understand why that is a fact about processes, not about shells.
- `Command::arg(format!(...))`-style string assembly of a *command line* to re-parse. Build `Command`s from argument vectors.
- `std::thread::sleep` in tests to "wait for the background job". Use `wait` (your builtin) or `Child::wait`.

---

## Concept labs (do these BEFORE the milestone that needs them)

### Lab 1 — before M4: the pipe that never closes (observe a hang, then fix it)

```rust
// check: ok norun
use std::io::Write;
use std::process::{Command, Stdio};
fn main() {
    let mut child = Command::new("cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"hi\n").unwrap();
    // drop(stdin);   // <- uncomment AFTER you have observed the behaviour
    let out = child.wait_with_output().unwrap();
    println!("{:?}", String::from_utf8_lossy(&out.stdout));
}
```

**Predict:** does it print, hang, or crash? Write down *which process is waiting for what*. **Run it** (be ready with Ctrl-C). Then uncomment the `drop` and run again. **Explain:** `cat` reads until EOF; EOF on a pipe arrives only when **every** write end is closed. `wait_with_output` closes `child.stdin` for you *if it is still there* — but you `take()`-ed it, so the local `stdin` is the last open write end, and it lives until the end of `main`. Rewrite the program so that the write end is dropped by *scope* instead of by an explicit `drop` call. Then answer: in a pipeline `a | b | c`, which handles does the parent hold right after spawning `b`, and which must it have dropped by the time it waits for `c`?

### Lab 2 — before M4: a partial move out of `Child`

```rust
// check: E0382
use std::process::{Command, Stdio};
fn main() {
    let mut child = Command::new("true").stdout(Stdio::piped()).spawn().unwrap();
    let out = child.stdout.unwrap();
    drop(out);
    let status = child.wait().unwrap();
    println!("{status}");
}
```

**Predict** the code and *which phrase* in the message tells you it is a partial move. **Run it.** Fix it **two ways**: (a) `child.stdout.take()` (what is left in the field? what type is it?); (b) borrow instead of move (`as_mut()`/`as_ref()`) when you only need to read. **Explain:** `Child` has public fields `stdin`/`stdout`/`stderr` of type `Option<ChildStdin>` etc.; moving one field out leaves the struct partially moved, so calling a `&mut self` method on it is rejected. `Option::take` replaces the field with `None` — a very common Rust idiom for "move out of something I only have `&mut` access to". You will use it every time a pipeline stage hands its stdout to the next.

### Lab 3 — before M3: what an exit status really is

```rust
// check: ok
use std::os::unix::process::ExitStatusExt;
use std::process::Command;
fn main() {
    let st = Command::new("sh").args(["-c", "kill -9 $$"]).status().unwrap();
    println!("{:?} {:?} {}", st.code(), st.signal(), st.success());
    let st = Command::new("sh").args(["-c", "exit 3"]).status().unwrap();
    println!("{:?} {:?}", st.code(), st.signal());
}
```

**Predict** both lines (what do you expect `code()` to be for a process killed by a signal?). **Run it.** **Explain:** on Unix the wait status packs *either* an exit code *or* a terminating signal; `ExitStatus::code()` is `None` for the latter, and shells report it as `128 + signal` in `$?`. Why is the type `Option<i32>` and not a bare `i32`? Write the function `fn shell_status(st: ExitStatus) -> i32` on paper first, then in code. Your own builtins also need a status: why can you not build an `ExitStatus` from `3` portably, and what does that suggest about *your* `Status` type?

### Lab 4 — before M7 (signals) or whenever you first need libc: calling C

```rust
// check: E0133
unsafe extern "C" {
    fn getpid() -> i32;
}
fn main() {
    println!("{}", getpid() > 0);
}
```

**Predict** the code and the phrase explaining why. **Run it.** Fix it **two ways**: (a) wrap the call in `unsafe { }` with a `// SAFETY:` comment saying what `getpid` requires of the caller (what *can* go wrong calling a function whose body you did not compile?); (b) declare it `safe fn getpid() -> i32;` inside the `unsafe extern` block, and answer *who* is now promising the call is safe, and where the `unsafe` keyword on the block marks that promise. **Explain:** edition 2024 requires `unsafe extern`: the block is where *you* assert the declared signature matches the real C function, which the compiler cannot check. A wrong signature is UB even if you never write another `unsafe`. Which of `getpid`, `kill(pid, sig)`, `signal(sig, handler)` would you mark `safe`? Defend each choice; `signal` takes a function pointer that will later run asynchronously, so what must be true of that function?

### Lab 5 — before M5: redirecting two streams to one file

```rust
// check: E0382
use std::fs::File;
use std::process::{Command, Stdio};
fn main() {
    let log = File::create("/tmp/sshell_lab5.log").unwrap();
    let st = Command::new("sh")
        .args(["-c", "echo out; echo err >&2"])
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log))
        .status()
        .unwrap();
    println!("{st}");
}
```

**Predict** the code and the line it points at. **Run it.** Fix it **two ways**: (a) `log.try_clone()` for one of the streams; (b) open the file *twice* (once with append mode via `OpenOptions`). Run both on a command that interleaves many lines on stdout and stderr, then `cat` the log. **Explain:** `try_clone` duplicates the descriptor (`dup`): both share **one** file offset, as `2>&1` does in a real shell. Two independent `open`s have **separate** offsets and overwrite each other unless the file is opened in append mode. Which of your two fixes models `> f 2>&1`, and what would `2>&1 > f` mean (order matters: draw the fd table after each redirect)?

---

## Requirements

**R1 — Invocation.** `sshell` (interactive if stdin is a terminal, via `std::io::IsTerminal`); `sshell -c 'cmd'`; `sshell script.sh`; or a script on stdin when stdin is not a terminal. Non-interactive mode prints no prompt and no job notifications except where stated. Exit status is that of the last command executed (or the `exit` argument).

**R2 — Lexing.** Words are sequences of segments. Single quotes: everything literal. Double quotes: literal except `$` expansion and the escapes `\\`, `\"`, `\$`, `` \` `` (no backtick substitution in v1: a backtick is literal). Unquoted: backslash escapes the next char (and `\<newline>` is a line continuation); `#` at the start of a word begins a comment to end of line. Operators: `|`, `||`, `&`, `&&`, `;`, `<`, `>`, `>>`, and fd-prefixed `2>`, `2>>`, and `2>&1`. Newline separates commands like `;`. Unterminated quote, trailing `\`, trailing `|`/`&&`/`||` yield `ParseError::Incomplete` (so the REPL can ask for another line with a `> ` prompt); other malformed input yields `ParseError::Syntax { pos, msg }`.

**R3 — Expansion.** After parsing: `$NAME`, `${NAME}`, `$?`, `$$`, `$0` (the script path, or `sshell` for `-c`/stdin); `~` and `~/path` at the start of an *unquoted* word expand to `$HOME`. **Unquoted** expansion results are split on runs of spaces/tabs/newlines (so `X="a b"; echo $X` passes two arguments); **quoted** results are not (`"$X"` passes one). An unquoted expansion that yields nothing contributes *no* word, but `""` contributes one empty word. No globbing in v1 (stretch).

**R4 — Grammar and AST.**
```text
list    := andor ( (';' | '&' | NEWLINE) andor )* [';' | '&']
andor   := pipeline ( ('&&' | '||') pipeline )*          # left associative, equal precedence
pipeline:= command ( '|' command )*
command := (WORD | redirect)+   |  (assignment)+ [command]
```
The grammar above is the skeleton; scripts also need these details, which it does not show: blank lines and leading newlines are ignored; newlines (and extra blank lines) are allowed after `&&`, `||` and `|` (that is what makes a trailing operator `Incomplete` rather than an error); a `;` with nothing before it (`a;;b`, a line starting with `;`) is a `Syntax` error.
`NAME=value` words before the command name set variables for that command only (and with no command, set shell variables).

**R5 — Execution semantics.**
1. `a && b` runs `b` only if `$?` is 0; `a || b` only if non-zero; `;` is unconditional. `$?` after a pipeline is the status of its **last** command.
2. A pipeline's stages are spawned left to right, each stdout connected to the next stdin; the shell waits for **all** stages.
3. Redirections are applied **in order, left to right**, after pipe connection (so `echo hi > f | cat` leaves `cat` with empty input and creates `f`). `>` truncates (creating with mode `0666 & !umask`), `>>` appends, `<` reads; a missing/unreadable file aborts that command with status 1 and a message naming the file, without spawning it. Relative redirect targets are resolved against the **shell's** cwd (see R6: the cwd lives in `ShellState`, so do not rely on the process-wide cwd).
4. `$?` values: exit code; `128 + n` if killed by signal `n`; **127** if the program is not found; **126** if found but not executable.
5. Environment of children: the exported variables only (`export NAME=value`, `export NAME`, `unset NAME`).

**R6 — Builtins.** `cd [dir]` (no arg → `$HOME`; `cd -` → `$OLDPWD`, prints the new directory; updates `PWD`/`OLDPWD`; keep the *logical* path you were given, joined and normalised, rather than `fs::canonicalize`: on macOS `/tmp` is a symlink to `/private/tmp`, so a canonicalising `cd /tmp; pwd` prints `/private/tmp` while `sh` prints `/tmp`), `pwd`, `echo [-n] args…`, `exit [n]`, `export`, `unset`, `history` (numbered list of the lines entered this session, in-memory), `jobs`, `wait [id]`, `true`, `false`. Builtins implement one trait and receive their input/output streams as parameters, never `println!`. A builtin that is the **only** command of a pipeline runs in the shell and may mutate shell state. The shell's cwd is a field of `ShellState` (applied to children with `Command::current_dir`), **not** the process-wide `std::env::set_current_dir`: a stage-local state copy cannot isolate a process-global. A builtin that is **one stage of a multi-stage pipeline** runs against a *copy* of the shell state (so `cd /tmp | cat` does not change the directory), with its stdout connected to the next stage via `std::io::pipe()`. `echo` with a closed downstream (`echo hi | true`) must not panic or hang (what does writing to a pipe with no reader return in Rust?).

**R7 — Background jobs.** `cmd &` (or a whole `a | b &`) spawns without waiting, records a job `{id, pids, command text}`, prints `[1] <pid>` **only in interactive mode**; finished jobs are reaped (`try_wait`) before each prompt and by `wait`/`jobs`; interactive mode prints `[1]+  Done   cmd`. At shell exit, children are not killed (document the choice). No zombies: a test starts `sleep 0.1 &`, calls `wait`, and verifies with `ps -o stat= -p <pid>` that the process is gone.

**R8 — Errors and messages.** All diagnostics go to stderr, prefixed `sshell: `. Command not found: `sshell: foo: command not found` (status 127). Parse errors do not execute any part of the line. In a script, a syntax error aborts with status 2.

**R9 — History/REPL.** The REPL reads a line, appends continuation lines while the parser says `Incomplete`, records the *complete* text in history, runs it, and loops. EOF (Ctrl-D) exits with the last status. `history` prints `    1  cmd` lines.

**R10 — Testability.** The core is `Shell<'io> { state: ShellState, out: &'io mut dyn Write, err: &'io mut dyn Write }` (or equivalent) with `run_line(&mut self, &str) -> Status`, so unit tests run lines against in-memory buffers (builtins write to `out`/`err`; flush them before spawning an external command, or `echo a; /bin/echo b` can print out of order when `out` is buffered); but **external commands** write to the real fds (they are real processes), so integration tests drive the *binary* and capture its stdout/stderr.

**Example session**
```text
$ sshell -c 'echo "a  b" | tr a-z A-Z; echo status=$?'
A  B
status=0
$ sshell -c 'ls /nonexistent 2> errs.txt || echo failed; cat errs.txt | wc -l'
failed
1
$ sshell -c 'nosuchcmd; echo $?; false || echo recovered'
sshell: nosuchcmd: command not found
127
recovered
```
*Portability note:* BSD/macOS `wc` left-pads its numbers (`       1`, `  100000`), GNU `wc` does not. Wherever this spec shows a `wc` count, compare it trimmed (or pipe through `tr -d ' '`), in tests and in the `sh` oracle comparison alike.

---

## Milestones

| # | What | Done when |
|---|---|---|
| M1 | Tokenizer with quotes/escapes/operators and a `Token`/`Word`/`Segment` model | 60+ table-driven tests including every R2 clause and `Incomplete` cases |
| M2 | Parser → AST (`List`/`AndOr`/`Pipeline`/`Command`/`Redirect`), `Display` for the AST | round-trip `parse(display(ast)) == ast` on 40 samples; error positions tested |
| M3 | Single external commands, `$?`, 127/126, env handling, `Status` type | R5.4–5.5; Lab 3 function; `export`/`unset` effects visible to children via `env` |
| M4 | Pipelines (external stages) with correct EOF behaviour | `yes | head -n1` terminates; `printf 'a\nb\n' | sort -r | head -1`; 5-stage pipeline; Lab 1 understood |
| M5 | Redirections incl. `2>&1`, ordering, error cases | R5.3; ordering tests for `> f 2>&1` vs `2>&1 > f`; 20-case table |
| M6 | Builtins, builtin stages via `io::pipe`, state copy semantics, `&&`/`||`/`;` | R6 complete; `cd /tmp | cat` test; `echo hi | true` does not hang |
| M7 | Background jobs, `jobs`, `wait`, reaping, REPL line editing basics (continuation, history) | R7, R9; zombie test |
| M8 | Integration test suite driving the binary + comparison oracle against `sh` | 40 scripts produce identical stdout+status under `sshell` and `sh` (documented list of intentional differences) |

*Rough effort per milestone:* M1 3h, M2 3h, M3 3h, M4 3h, M5 3h, M6 4h, M7 3h, M8 3h (about 25 h).

**Think first / Checkpoint:**

- **M1.** *Think first:* What is the type of a token and why is "a word" not a `String`? Where is the quote information kept so expansion can later distinguish `$X` from `"$X"`? *Checkpoint:* tokenise `a"b c"'d e'\ f` by hand and give the single word's segments.
- **M2.** *Think first:* Write the grammar as one function per rule. Where do `&&`/`||` bind relative to `|` and `;`? What does your AST look like for `a | b && c &`? Which enum variants *cannot* represent an illegal program (an empty pipeline)? *Checkpoint:* show that a non-empty pipeline is guaranteed by your types (e.g. a `first` plus `rest: Vec<_>`), or justify why you used `Vec` and a runtime check.
- **M3.** *Think first:* What are the exact values of `ErrorKind` that `spawn` returns for "no such file" and "permission denied", and how do they map to 127/126? What is the type of `Status`? *Checkpoint:* why do `127` and `126` come from the *shell*, not from the child?
- **M4.** *Think first:* Draw, for `a | b | c`, every pipe end: who creates it, who owns it after each `spawn`, who closes it. How many `Stdio` conversions move a handle out of the parent? What happens to the parent's copies when it is *not* the last stage? *Checkpoint:* explain `yes | head -n1` end-to-end: who gets which signal or error, and why does the loop terminate?
- **M5.** *Think first:* Model the three standard streams of a command as `stdin: Source`, `stdout: Sink`, `stderr: Sink` with `enum Sink { Inherit, Null, File(File), PipeWriter(PipeWriter) }`. How do you evaluate `2>&1` against that model? What does `try_clone` do to ownership? *Checkpoint:* give the final table for `cmd > a 2>&1 | other`.
- **M6.** *Think first:* A builtin that writes 1 MB into a pipe whose reader has not started deadlocks. In what order must you spawn the *next* stage and run the builtin? Does the builtin need its own thread? *Checkpoint:* why must the writer end be dropped before waiting on the downstream process, and how does your code guarantee that?
- **M7.** *Think first:* What data structure holds jobs and who owns the `Child`ren? `try_wait` needs `&mut Child`; where does the borrow checker want that to live? *Checkpoint:* what happens to a job whose `Child` is dropped without `wait`? (Look at the docs for `Child`'s `Drop`.)
- **M8.** *Think first:* What are the deliberate differences from `sh` (history, no globbing, `~` rules)? List them *before* writing the comparison runner so you do not "fix" the oracle by editing it.

---

## Implementation guidance

### Suggested layout (signatures only)

```text
src/lib.rs       pub mod lexer, ast, parser, expand, state, exec, builtins, job, status;
src/lexer.rs     pub struct Lexer<'s>;  pub enum Token;  pub struct Word { pub segs: Vec<Seg> };  pub enum Quote { None, Single, Double }
src/ast.rs       List, AndOr, Pipeline, Command, Redirect
src/parser.rs    pub fn parse(src: &str) -> Result<List, ParseError>
src/expand.rs    fn expand_word(&ShellState, &Word) -> Vec<OsString>
src/exec.rs      pub struct Shell<'io>;  impl Shell<'_> { pub fn run_line(&mut self, line: &str) -> Status }
src/builtins.rs  pub trait Builtin;  pub fn lookup(name: &OsStr) -> Option<&'static dyn Builtin>
src/job.rs       pub struct JobTable;  src/status.rs  pub struct Status(i32)
src/bin/sshell.rs  argument handling, REPL loop
tests/cli.rs     integration tests using env!("CARGO_BIN_EXE_sshell")
```
```rust
pub trait Builtin { fn name(&self) -> &'static str; fn run(&self, args: &[OsString], io: &mut BuiltinIo<'_>, sh: &mut ShellState) -> Status; }
pub struct BuiltinIo<'a> { pub stdin: &'a mut dyn std::io::Read, pub stdout: &'a mut dyn std::io::Write, pub stderr: &'a mut dyn std::io::Write }
pub enum ParseError { Incomplete(Needed), Syntax { pos: usize, msg: &'static str } }
pub struct Status(pub i32);   impl From<std::process::ExitStatus> for Status
```
Stretch signal bindings (signatures only; `usize`/`i32` widths are for 64-bit Unix; `pid_t` is `i32` on both macOS and Linux; the integer value of `SIGINT` is 2 on both, but **`SIGCHLD`, `SIGTSTP` and others differ between macOS and Linux**, so look them up per OS with `cfg(target_os)`):
```rust
unsafe extern "C" { fn kill(pid: i32, sig: i32) -> i32; fn signal(sig: i32, handler: usize) -> usize; }
extern "C" fn on_sigint(_sig: i32);
```

### Decisions you must make and justify in `DESIGN.md`

- **Word representation:** `Vec<Seg>` with quote info (needed for R3) vs a single string with escape markers. Which makes `"$X"` vs `$X` possible, and which makes tokenizer tests easiest?
- **Who owns shell state in a pipeline?** `ShellState: Clone` and a stage-local copy (R6) vs `&mut` access guarded by "is this stage a builtin?" checks. Clone is *semantically required* here; explain exactly which fields (cwd, vars, jobs?) the copy should and should not include (can a *copy* of a job table be correct?).
- **How does a pipeline's executor represent a stage?** `enum Stage { External(Child), Builtin(JoinHandle<Status>) }` or run builtins synchronously after spawning the downstream processes (needs no thread). Compare the failure modes (deadlock vs thread cost) and choose.
- **Status type:** `Status(i32)`, an enum `Exited(i32) | Signaled(i32)`, or `ExitCode`? What does `$?` need and what does `exit` need?
- **Error strategy:** is "command not found" an `Err` that unwinds to the line runner, or a `Status(127)` produced at the spawn site? Who prints the message? What does `&&`/`||` need from it? Write the one-sentence rule you follow.
- **Reaping policy:** reap on each prompt only, or also opportunistically (e.g. before every command)? What is the cost of each?
- **Where does the REPL read lines** (a `BufRead` generic parameter makes tests trivial) and how does `Incomplete` feed back into it without losing the partial line?

### Compiler errors you WILL hit

- **E0382 partial move of `child`** (Lab 2); and **E0382 use of moved value `log`** (Lab 5): a handle converted into `Stdio` is gone. The compiler is encoding "this fd now belongs to the child setup".
- **E0499 / E0502 on the job table** when you iterate `jobs.iter()` and call `try_wait` (needs `&mut Child`) or remove finished jobs while iterating. Shape: `iter_mut`, `retain_mut`, or collect finished ids first.
- **E0596 cannot borrow as mutable** when a `Command` builder is stored in an immutable binding: `Command::arg` takes `&mut self` and returns `&mut Command`, so chains work on a temporary but `let cmd = Command::new(..); cmd.arg(..)` does not. Understand why a temporary can be mutated at all.
- **E0507 cannot move out of `self.pipes[i]`/index** when you try to take a `PipeReader` out of a `Vec`. Shape: `Vec<Option<_>>` + `take()`, or `into_iter()`/`drain(..)`, or `std::mem::replace`.
- **E0277 the size for values of type `dyn Write` cannot be known** when you write `fn run<W: Write>(w: &mut W)` and pass a `&mut dyn Write`. Shape: `W: Write + ?Sized` (explain `?Sized`), or take `&mut dyn Write` directly. (`impl Write` by value accepts a `&mut dyn Write` because `&mut W: Write` for `W: ?Sized`: find that impl in the docs.)
- **E0133 call to unsafe function** (Lab 4). Also note that casting a function *item* straight to an integer (`on_int as usize`) triggers a lint on current compilers (`function_casts_as_integer`); go through the pointer type, `on_int as extern "C" fn(i32) as usize`, and say in a comment what the C side receives.
- **E0277 `OsString` doesn't implement `Display`** when you `format!("{}", arg)`: there is deliberately no lossless text form. Use `push`, `OsString::from`, `Path::display()` for messages only, and build arguments with `OsString` operations rather than detouring through `String`.

### Hints

<details><summary>Hint 1 (nudge): the lexer is a state machine</summary>
Three states (unquoted, single-quoted, double-quoted) plus "just saw backslash". Write the transition table on paper: for each (state, char) what do you append, and which state do you move to? Keep the current word's segments in a `Vec<Seg>` and flush on whitespace/operator *only in the unquoted state*.
</details>

<details><summary>Hint 2 (concept): precedence is call structure</summary>
`list` calls `andor`, which calls `pipeline`, which calls `command`; each loops while it sees *its own* operator. `|` therefore binds tighter than `&&`, which binds tighter than `;`/`&`. Do not use a precedence table.
</details>

<details><summary>Hint 3 (concept): connecting stages</summary>
After `spawn`, a stage's `child.stdout` is `Option<ChildStdout>`. `Stdio: From<ChildStdout>`, so the next stage's `.stdin(Stdio::from(prev_stdout))` **moves** the parent's end into the setup of the next child; once that child is spawned the parent holds neither end -- **provided the `Command` value that received the `Stdio` is dropped too**. `Command` stores its `stdin`/`stdout`/`stderr` configuration (including the moved fd) until the `Command` itself is dropped, so a `Command` kept alive in a loop variable or `Vec` past the spawn still holds the write end and the downstream stage never sees EOF. Build each `Command` inside a helper function or a block (or `drop` it right after `spawn`), and verify the hang by keeping one alive. Keep `prev_stdout: Option<ChildStdout>` as a loop variable and `take()` it. The *last* stage's stdout is inherited (or redirected). The first stage's stdin is inherited (or redirected).
</details>

<details><summary>Hint 4 (concept): builtins in the middle of a pipeline</summary>
`let (r, w) = std::io::pipe()?;` gives `PipeReader`/`PipeWriter`; `Stdio: From<PipeReader>` and `From<PipeWriter>`. For `echo hi | cat`: create the pipe, spawn `cat` with `Stdio::from(r)` (moving `r`), then run the builtin with `&mut w` as its stdout, then `drop(w)`, then wait. Draw what happens if you drop `w` *after* `wait()`. Draw what happens to a builtin run *before* spawning `cat` when it writes more than the pipe's buffer.
</details>

<details><summary>Hint 5 (shape): applying redirects in order</summary>
Start from `(stdin, stdout, stderr) = (Inherit, <pipe or Inherit>, Inherit)`. Fold over the redirect list: `Out(path)` replaces `stdout` with a freshly opened `File`; `Dup{ 2 → 1 }` sets `stderr` to *a clone of the current `stdout`* (match on the enum: `File(f) => File(f.try_clone()?)`, `PipeWriter(w) => …`, `Inherit => …`). Convert to `Stdio` only at the end, once, with `Stdio::from`. Draw the fd table for `2>&1 > f` to see why the fold order is the semantics.
</details>

<details><summary>Hint 6 (shape): testing a shell without a TTY</summary>
Integration tests spawn the binary with `Command::new(env!("CARGO_BIN_EXE_sshell"))`, `.arg("-c").arg(script)`, `.output()`. For stdin scripts: `.stdin(Stdio::piped())`, write the script, drop the stdin handle (Lab 1!), then `wait_with_output`. Compare against `sh` by running both on the same script in a fresh temp directory and asserting equal stdout and status.
</details>

<details><summary>Hint 7 (shape, stretch): a signal handler and its flag</summary>
The handler can only do async-signal-safe work: store into a static `AtomicBool` and return. The main loop polls the flag between commands. Use `Ordering::Relaxed` and justify in a comment why no stronger ordering is required (the flag publishes no other data) — and why that argument would fail if the handler also wrote to a `static mut` buffer. Install a *handler*, not `SIG_IGN`: dispositions set to "ignore" are inherited across `exec`, while caught signals are reset to default in the new program image. Verify this empirically with a child that sleeps and a `kill -INT` sent to it.
</details>

---

## Acceptance criteria

- `cargo test` green with ≥ 150 tests: lexer table (R2), parser (R4, including every `Incomplete` and `Syntax` case with positions), expansion (R3, including word splitting), executor unit tests over in-memory streams for builtins, and integration tests for every R5/R7 rule.
- **Pipeline correctness:** `yes | head -n1`, `seq 1 100000 | wc -l` (100000, left-padded on macOS), `printf x | cat | cat | cat`, and a 1 MB payload through 4 stages complete in < 2 s and leave no zombie or stray process (verify with `ps`).
- **Redirect table:** 20 cases including ordering (`> f 2>&1` vs `2>&1 > f`), appending, missing input file, unwritable directory, redirect on a builtin, redirect on a pipeline stage.
- **Status table:** exit 0/1/2/127/126, killed by `SIGKILL` (137), `exit 300` (wraps to 44: explain), `$?` after `&&`/`||` chains.
- **No panics:** a fuzz test feeds 50 000 random strings over the alphabet `a b | & ; < > ' " \ $ { } = ~ # \n space` (generated by an LCG) to `parse` and to `run_line` against `/bin/true`-only commands, asserting no panic and no hang (global timeout). Property test: an input that is `Incomplete` because of an unterminated single quote stays `Incomplete` when any characters other than `'` are appended; say why the same property is *false* for a trailing `|` or `\`.
- `echo hi | true`, `cd /tmp | cat`, `cat < /nonexistent`, `cat > /nonexistent-dir/f`, and 100 sequential `sleep 0 &` jobs produce the documented results with no hang.
- `cargo clippy --all-targets -- -D warnings` clean; every `unsafe` block (stretch only) has a `// SAFETY:`; `#![forbid(unsafe_code)]` in the non-stretch build (gate the signal module behind a Cargo feature and `#![cfg_attr(not(feature = "signals"), forbid(unsafe_code))]`).
- `DESIGN.md` with the pipe-ownership diagram for a 3-stage pipeline with one builtin stage, and the oracle-difference list.

---

## Reflection (write in DESIGN.md)

1. After `Command::spawn` returns for stage *k* of a pipeline, which file descriptors does the parent process hold, and which Rust values own them? Which line of your code closes each?
2. Why is `child.stdout.take()` needed instead of `child.stdout.unwrap()`? State the general rule about moving out of a field of a struct you do not fully own.
3. **What would break if** you spawned all stages first and only then connected them (assuming that were possible), or if you kept a clone of the pipe's write end in the parent while waiting? Run the second variant and describe what you observe.
4. Why do `cd`, `exit` and `export` have to be builtins? Phrase it as a statement about processes, then explain what `cd /tmp | cat` shows about *which process* the builtin runs in.
5. `Command::new("ls").arg("-l")` — in what exact sense is `arg` borrowing and returning `&mut Command`, and why does that make both `let mut c = Command::new(..); c.arg(..);` and the one-line chain work?
6. **How would this look in your first language and why is the Rust version different?** Think about: calling `fork`/`dup2`/`close` by hand and forgetting one `close`; what in your Rust code makes the forgotten-close bug harder to write (and where could it still happen)?
7. Why is `OsString` required for arguments? Show an argument that `String` cannot hold (e.g. the bytes `a\xffb`) and how your shell passes it through `echo` and `/bin/echo`. Since `parse` takes `&str`, get the bytes in via an environment variable: `X=$(printf 'a\377b') sshell -c 'echo "$X"' | od -c`. Do not try to *create a file* with such a name on macOS: APFS rejects non-UTF-8 names (`Illegal byte sequence`); on Linux ext4/tmpfs it works.
8. Your `ShellState: Clone` for builtin stages: is it a performance problem, and is it the *right* semantic? What does a real shell do instead (a forked process: copy-on-write of the whole address space)? What is the analogy?

---

## Stretch goals

1. **Signal handling:** ignore-by-handler `SIGINT` in interactive mode so Ctrl-C kills the foreground child but not the shell; `kill` builtin using your own `kill(2)` binding; document each `unsafe` contract. Preview of module 11: what makes `extern "C" fn on_sigint(i32)` sound to run at *any* instruction boundary?
2. **Process groups and job control** (`setpgid`, `tcsetpgrp`, `fg`, `bg`, Ctrl-Z): requires `pre_exec` (unsafe) or `CommandExt::process_group` (stable, safe) — find out which parts need `unsafe` and which do not.
3. **Globbing** (`*`, `?`, `[a-z]`) using your `rex` engine from [project 28](28-rex.md) or a hand-written matcher; sorted results; quoted globs are literal.
4. **Command substitution** `$(cmd)` and `` `cmd` ``: run the nested list with its stdout captured via `io::pipe`; strip trailing newlines; think about deadlock if the child fills the pipe while you wait.
5. **Here-documents** (`<<EOF`) and here-strings; a writer thread feeding a pipe (`std::thread::scope`) — compare with writing into the pipe from the main thread (what deadlocks?).
6. **Line editing:** raw-mode terminal input (`termios` via your own `extern` binding, `unsafe`), history navigation with arrow keys, tab completion over `$PATH` — the first project in this series that *needs* `unsafe` for something std does not wrap.

---

## Further reading

- POSIX Shell Command Language (pubs.opengroup.org, "Shell & Utilities → Shell Command Language"): quoting (§2.2), word expansions (§2.6), redirection (§2.7), exit status (§2.8.2).
- *The Linux Programming Interface* (Kerrisk), ch. 24–28 (process creation, exec), ch. 44 (pipes), ch. 20–22 (signals) — for what `Command` is wrapping.
- Rust Book: ch. 15.3 (`Drop`), ch. 9 (errors), the trait-objects section, and the "Unsafe Rust" section of the advanced-features chapter.
- std docs: `std::process::{Command, Child, ExitStatus, Stdio}`, `std::io::pipe`, `std::os::unix::process::{CommandExt, ExitStatusExt}`, `std::io::IsTerminal`, `std::ffi::{OsStr, OsString}`, `std::fs::File::try_clone`.
- The Rustonomicon, "FFI" and "Races"; the Rust Reference, "External blocks" (`unsafe extern`, `safe`/`unsafe` item qualifiers).
- Rust Atomics and Locks (Mara Bos), ch. 2–3, for why `Relaxed` is enough for a flag that publishes nothing else.
