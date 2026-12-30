# 11 — Command: undo, redo, macros and replay

The Command pattern turns "an operation" into a value you can store, undo, repeat, send elsewhere or write to disk. In Rust the value is usually an `enum` and the receiver is passed in at execution time, which sidesteps the borrowing traps of the textbook design. Read this after [project 02](../projects/02-minivm.md) (instructions as data), [project 16](../projects/16-textbuf.md) (editor operations and snapshots) and [project 33](../projects/33-sshell.md) (a parsed command line is a command value).

## The problem

An editor wants Undo, Redo, "repeat last action", macro recording and a crash-recovery log. All four need the same thing: every edit must exist as data that can be applied, reversed and stored.

```text
editor.insert(5, "hello");   // how do I undo exactly this, and replay it later?
```

## The tempting-but-wrong version

The textbook version: each command object *holds a reference to its receiver* and has `execute`/`undo` methods. The history is a `Vec<Box<dyn Command>>`.

```rust,compile_fail E0499
struct Doc { text: String }

trait Command {
    fn execute(&mut self);
    fn undo(&mut self);
}

struct Insert<'a> { doc: &'a mut Doc, at: usize, text: String }
impl Command for Insert<'_> {
    fn execute(&mut self) { self.doc.text.insert_str(self.at, &self.text); }
    fn undo(&mut self) { self.doc.text.replace_range(self.at..self.at + self.text.len(), ""); }
}

fn main() {
    let mut doc = Doc { text: String::new() };
    let mut history: Vec<Box<dyn Command>> = Vec::new();
    history.push(Box::new(Insert { doc: &mut doc, at: 0, text: "a".into() }));
    history.push(Box::new(Insert { doc: &mut doc, at: 1, text: "b".into() })); // error[E0499]
    for c in history.iter_mut() { c.execute(); }
}
```

What is wrong:

- Two live commands cannot both hold `&mut Doc`; a history *is* many live commands. The "fix" with `Rc<RefCell<Doc>>` makes every command a runtime-checked shared mutable pointer, and one command executing while another is borrowed becomes a panic.
- Commands tied to a lifetime `'a` cannot be stored in the editor that owns the document (self-referential struct), nor sent to another thread or saved to a file.
- A command that stores a reference cannot be serialized: a reference is not data.

## The idiomatic Rust version

Commands carry only *data* (positions, text). The receiver is a parameter of `apply`. Applying a command returns its **inverse**, which is exactly what goes on the undo stack.

```rust
#[derive(Debug, Clone, PartialEq)]
enum Cmd {
    Insert { at: usize, text: String },
    Delete { at: usize, len: usize },
}

#[derive(Default)]
struct Editor {
    text: String,
    undo: Vec<Cmd>, // inverses of what was done
    redo: Vec<Cmd>,
    recording: Option<Vec<Cmd>>, // macro in progress
}

impl Cmd {
    /// Applies the command and returns the command that reverses it.
    fn apply(&self, text: &mut String) -> Cmd {
        match self {
            Cmd::Insert { at, text: t } => {
                text.insert_str(*at, t);
                Cmd::Delete { at: *at, len: t.len() }
            }
            Cmd::Delete { at, len } => {
                let removed: String = text.drain(*at..*at + *len).collect();
                Cmd::Insert { at: *at, text: removed } // the inverse carries the lost data
            }
        }
    }
}

impl Editor {
    fn run(&mut self, cmd: Cmd) {
        let inverse = cmd.apply(&mut self.text);
        self.undo.push(inverse);
        self.redo.clear(); // a new edit invalidates the redo branch
        if let Some(m) = &mut self.recording { m.push(cmd); }
    }
    fn undo(&mut self) -> bool {
        let Some(inv) = self.undo.pop() else { return false };
        let redo = inv.apply(&mut self.text);
        self.redo.push(redo);
        true
    }
    fn redo(&mut self) -> bool {
        let Some(cmd) = self.redo.pop() else { return false };
        let inv = cmd.apply(&mut self.text);
        self.undo.push(inv);
        true
    }
    fn replay(&mut self, script: &[Cmd]) { for c in script { self.run(c.clone()); } }
}

fn main() {
    let mut e = Editor { recording: Some(vec![]), ..Editor::default() };
    e.run(Cmd::Insert { at: 0, text: "hello".into() });
    e.run(Cmd::Insert { at: 5, text: " world".into() });
    e.run(Cmd::Delete { at: 0, len: 1 });
    println!("{:?}", e.text);
    e.undo(); e.undo();
    println!("{:?}", e.text);
    e.redo();
    println!("{:?}", e.text);

    let script = e.recording.take().unwrap();
    let mut fresh = Editor::default();
    fresh.replay(&script);
    println!("replayed: {:?} ({} commands)", fresh.text, script.len());
}
```

Decisions:

- `apply(&self, &mut String) -> Cmd`: the inverse is computed *at apply time* because only then is the deleted text known. Storing inverses (not "the command plus an undo method") means undo and redo are the same operation run on different stacks.
- `Cmd` is `Clone + Debug + PartialEq`. Macro recording is `Vec<Cmd>`; replaying is a loop. Tests assert on command lists, not on string output.
- The receiver is not stored in the command, so no lifetimes, no `RefCell`, and the history can live in the same struct as the document.

## Why this works in Rust

- **Data-only enums are `'static`, `Send`, `Clone` and serializable** with no ceremony, which is exactly what a log or a worker queue needs.
- **Passing `&mut Receiver` at the call site** keeps exclusive access short: it lasts for one `apply` call, so the editor can freely mix `self.undo.push(..)` and `cmd.apply(&mut self.text)` (disjoint field borrows; the borrow checker sees `self.text` and `self.undo` as separate paths).
- **Returning the inverse** uses ownership well: the removed text is *moved* into the inverse command rather than copied from a backup.
- **Exhaustive `match`**: adding `Cmd::Replace` forces you to write its inverse in the same place, so an operation can never lack an undo.

### Alternative: snapshots instead of inverses

When computing an inverse is hard (a tree edit, a bulk transformation), save the *previous state* instead. With persistent or copy-on-write data a snapshot is cheap.

```rust
use std::rc::Rc;

struct Doc { text: Rc<String>, history: Vec<Rc<String>> }

impl Doc {
    fn edit(&mut self, f: impl FnOnce(&mut String)) {
        self.history.push(Rc::clone(&self.text)); // O(1): bumps a refcount
        f(Rc::make_mut(&mut self.text));          // clones the string now, because it is shared
    }
    fn undo(&mut self) -> bool {
        match self.history.pop() { Some(prev) => { self.text = prev; true } None => false }
    }
}

fn main() {
    let mut d = Doc { text: Rc::new("abc".into()), history: vec![] };
    d.edit(|s| s.push_str("def"));
    d.edit(|s| s.make_ascii_uppercase());
    println!("{} (strong={})", d.text, Rc::strong_count(&d.text));
    d.undo();
    println!("{}", d.text);
    d.undo();
    let more = d.undo();
    println!("{} {more}", d.text);
}
```

`Rc::make_mut` clones only when the value is shared, which after a snapshot it always is. For a plain `String` this snapshot is O(n) per edit, no better than copying; the pattern pays off when the data structure shares structure between versions, such as the persistent rope in [project 16](../projects/16-textbuf.md) v2, where a snapshot is O(1) and an edit copies only a path of nodes.

### Alternative: closures as commands

For in-process, one-shot work with no serialization need, a closure pair is the smallest command.

```rust
type Step = Box<dyn FnMut(&mut Vec<i32>)>;
struct Action { redo: Step, undo: Step }

fn main() {
    let mut data = vec![1, 2, 3];
    let mut push = Action {
        redo: Box::new(|v| v.push(9)),
        undo: Box::new(|v| { v.pop(); }),
    };
    let mut stack: Vec<Action> = Vec::new();
    (push.redo)(&mut data);
    stack.push(push);
    println!("{data:?}");
    let mut last = stack.pop().unwrap();
    (last.undo)(&mut data);
    println!("{data:?}");
}
```

### Serialization: the payoff of data-only commands

A recovery log is one command per line. A hand-written format is enough, and the parser is a `match`.

```rust
#[derive(Debug, PartialEq)]
enum Cmd { Insert { at: usize, text: String }, Delete { at: usize, len: usize } }

impl Cmd {
    fn to_line(&self) -> String {
        match self {
            Cmd::Insert { at, text } => format!("I {at} {}", text.escape_default()),
            Cmd::Delete { at, len } => format!("D {at} {len}"),
        }
    }
    fn parse(line: &str) -> Result<Cmd, String> {
        let mut it = line.splitn(3, ' ');
        let num = |s: Option<&str>| s.ok_or("missing field".to_string())?.parse::<usize>().map_err(|e| e.to_string());
        match it.next() {
            Some("I") => {
                let at = num(it.next())?;
                // note: a real format must also unescape; this demo keeps ASCII text without escapes
                Ok(Cmd::Insert { at, text: it.next().unwrap_or("").to_string() })
            }
            Some("D") => Ok(Cmd::Delete { at: num(it.next())?, len: num(it.next())? }),
            other => Err(format!("unknown command {other:?}")),
        }
    }
}

fn main() {
    let cmds = [Cmd::Insert { at: 0, text: "hi there".into() }, Cmd::Delete { at: 2, len: 6 }];
    let log: Vec<String> = cmds.iter().map(Cmd::to_line).collect();
    println!("{log:?}");
    let back: Result<Vec<Cmd>, String> = log.iter().map(|l| Cmd::parse(l)).collect();
    assert_eq!(back.unwrap(), cmds);
    println!("{:?}", Cmd::parse("X 1"));
}
```

Note the `Result<Vec<_>, _>` collect: one bad line fails the whole replay, which is usually what a recovery log wants.

## Variants and trade-offs

| Encoding | Serializable | Open to new commands | Undo strategy | Cost |
|---|---|---|---|---|
| `enum Cmd` (data) | yes | no (closed) | inverse returned by `apply` | tiny; no allocation per command beyond its data |
| `Box<dyn Command>` with `apply(&self, &mut R)` | only with extra effort | yes | `fn undo` per type | one allocation each, a vtable call |
| closures `Box<dyn FnMut(&mut R)>` | no | yes | pair of closures | allocation per closure, captured state |
| snapshots (`Rc`/persistent data) | n/a | n/a | restore old version | O(1) with sharing, O(n) without |
| event sourcing (log of commands, replayed from empty) | yes | closed | rebuild from log or checkpoint | replay time grows; add checkpoints |

Guidance:

- Inverse commands are compact but require every operation to be invertible. Snapshots work for any change but cost memory unless structure is shared. Many real editors use both: inverses for typing, snapshots for big operations.
- **Merge** adjacent commands (typing "a","b","c" as one `Insert`) before pushing to the undo stack, or users must press Ctrl-Z once per keystroke.
- **Bound** the history (`VecDeque` with a capacity) for long sessions.
- When NOT to use Command: if you never need undo, queueing, logging or replay, a method call is the command. A trait object per method call is ceremony.
- Avoid `Box<dyn Command>` holding a `&mut Receiver`; pass the receiver to `apply` instead.

## Seen in the standard library

```rust
use std::sync::mpsc;
use std::thread;

type Job = Box<dyn FnOnce() -> u32 + Send + 'static>;

fn main() {
    // A job queue is a Command pattern: closures are commands, a channel is the queue.
    let (tx, rx) = mpsc::channel::<Job>();
    let worker = thread::spawn(move || rx.into_iter().map(|job| job()).sum::<u32>());
    for n in 1..=3 { tx.send(Box::new(move || n * 10)).unwrap(); }
    drop(tx);
    println!("sum = {}", worker.join().unwrap());

    // `mem::take` and `Vec::drain` are the everyday tools for building inverse commands.
    let mut s = String::from("hello world");
    let removed: String = s.drain(..6).collect();
    let old = std::mem::take(&mut s);
    println!("{removed:?} {old:?} {s:?}");
}
```

`Box<dyn FnOnce() + Send>` is the std-shaped command type (it is what thread pools such as the one in the Rust book use). `Vec::drain`, `String::drain`, `mem::take` and `mem::replace` are the primitives for capturing what an edit destroyed. `std::process::Command` is a *builder* in the Rust sense, not an undoable command.

## Apply it

1. In [project 16](../projects/16-textbuf.md), implement `Cmd::{Insert, Delete}` on your gap buffer with `apply -> inverse`. *Self-check*: what must `Delete`'s inverse carry that `Delete` itself does not?
2. In [project 16](../projects/16-textbuf.md) v2 (rope), replace the inverse stack with a `Vec<Rope>` of snapshots. *Self-check*: measure memory after 10,000 single-character edits; why is it much smaller than 10,000 copies of the text?
3. In [project 02](../projects/02-minivm.md), the instruction enum is already a command set. Add a trace recorder that stores executed `Instr` values and a `replay(&[Instr])` entry point. *Self-check*: which instructions are not safe to replay blindly (I/O, randomness) and how would you mark them?
4. In [project 33](../projects/33-sshell.md), make `history` store parsed AST values rather than strings, and add `!!` to re-run the last one. *Self-check*: what does the re-run need to clone, and what must be re-expanded (variables, globs)?

## Checklist

- Do my commands own plain data, with no references to the thing they act on?
- Does `apply` return the inverse, so undo and redo share one code path?
- Does a new edit clear the redo stack?
- Can I serialize the command list and replay it into an empty document to get the same result?
- Are adjacent small commands merged, and is history bounded?
- Would a snapshot be simpler than an inverse for this operation?
- Is the command set open (needs `dyn`) or closed (enum)? Did I choose accordingly?
