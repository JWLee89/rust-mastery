//! # ex08 — From frames to typed commands (parse, don't validate)
//!
//! **Difficulty:** ★★
//!
//! **Goal:** turn a RESP `Frame` (ex07) into a strongly-typed `Command` enum. After this layer,
//! the database never sees "a list of byte strings"; it sees `Command::Set { .. }` with every
//! option already validated. All protocol errors are produced here, with Redis-compatible
//! messages, so the execution layer (ex09) has no error paths for malformed input.
//!
//! Supported (case-insensitive command names):
//!
//! ```text
//!   PING [msg]            ECHO msg            GET key
//!   SET key value [EX seconds | PX millis] [NX | XX]
//!   DEL key [key ...]     EXISTS key [key ...]
//!   EXPIRE key seconds    TTL key             INCR key
//!   PUBLISH channel msg   SUBSCRIBE channel [channel ...]
//! ```
//!
//! **Concepts:** enums as a closed set of valid states, `<[T; N]>::try_from(vec)` to check
//! arity *and* move the elements out in one step, `next()`-driven option parsing,
//! `eq_ignore_ascii_case` (no allocation for case-insensitive compare), error → wire mapping.
//!
//! **Hints (progressive):**
//! 1. First convert the frame to `Vec<Vec<u8>>` (every element must be a non-null bulk string;
//!    otherwise `CommandError::Protocol`).
//! 2. `match` on the upper-cased name; inside, `match <[Bytes; 1]>::try_from(args)` gives
//!    `Ok([key])` (owned, no clone) or `Err(_)` → `WrongArity("get")`.
//! 3. For SET options, loop over the remaining args with an index; `EX`/`PX` consume the next
//!    arg as a positive integer; seeing two expiry options or both NX and XX is a syntax error.
//!
//! **Run:** `cargo test -p m15-exercises ex08`

use crate::ex07_resp_parser::Frame;
use std::fmt;

pub type Bytes = Vec<u8>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetCondition {
    /// Only set if the key does **not** exist.
    Nx,
    /// Only set if the key **does** exist.
    Xx,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Ping(Option<Bytes>),
    Echo(Bytes),
    Get(Bytes),
    Set {
        key: Bytes,
        value: Bytes,
        /// Expiry normalized to milliseconds, whichever of EX/PX was used.
        expire_ms: Option<u64>,
        condition: Option<SetCondition>,
    },
    Del(Vec<Bytes>),
    Exists(Vec<Bytes>),
    Expire {
        key: Bytes,
        seconds: i64,
    },
    Ttl(Bytes),
    Incr(Bytes),
    Publish {
        channel: Bytes,
        message: Bytes,
    },
    Subscribe(Vec<Bytes>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// Frame is not a non-empty array of bulk strings.
    Protocol,
    UnknownCommand(String),
    /// Holds the lower-case command name, as Redis prints it.
    WrongArity(String),
    Syntax,
    NotAnInteger,
    InvalidExpire,
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::Protocol => {
                f.write_str("ERR Protocol error: expected array of bulk strings")
            }
            CommandError::UnknownCommand(c) => write!(f, "ERR unknown command '{c}'"),
            CommandError::WrongArity(c) => {
                write!(f, "ERR wrong number of arguments for '{c}' command")
            }
            CommandError::Syntax => f.write_str("ERR syntax error"),
            CommandError::NotAnInteger => {
                f.write_str("ERR value is not an integer or out of range")
            }
            CommandError::InvalidExpire => f.write_str("ERR invalid expire time in 'set' command"),
        }
    }
}

impl std::error::Error for CommandError {}

impl CommandError {
    /// The error as it goes back on the wire.
    pub fn to_frame(&self) -> Frame {
        Frame::Error(self.to_string())
    }
}

fn parse_i64(arg: &[u8]) -> Result<i64, CommandError> {
    std::str::from_utf8(arg)
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or(CommandError::NotAnInteger)
}

fn args_of(frame: Frame) -> Result<Vec<Bytes>, CommandError> {
    let Frame::Array(Some(items)) = frame else {
        return Err(CommandError::Protocol);
    };
    if items.is_empty() {
        return Err(CommandError::Protocol);
    }
    // `collect` into `Result<Vec<_>, _>` stops at the first error.
    items
        .into_iter()
        .map(|f| match f {
            Frame::Bulk(Some(b)) => Ok(b),
            _ => Err(CommandError::Protocol),
        })
        .collect()
}

impl Command {
    pub fn from_frame(frame: Frame) -> Result<Command, CommandError> {
        let mut args = args_of(frame)?;
        // Take ownership of the arguments by moving them out of the Vec: no clones.
        let name_bytes = args.remove(0);
        let name = String::from_utf8_lossy(&name_bytes).to_ascii_uppercase();
        let arity = || CommandError::WrongArity(name.to_ascii_lowercase());

        // `<[Bytes; N]>::try_from(Vec)` succeeds only if `len == N`, and moves the elements
        // into an array we can destructure: arity check + ownership transfer, zero clones.
        let cmd = match name.as_str() {
            "PING" => match args.len() {
                0 => Command::Ping(None),
                1 => Command::Ping(args.pop()),
                _ => return Err(arity()),
            },
            "ECHO" => match <[Bytes; 1]>::try_from(args) {
                Ok([msg]) => Command::Echo(msg),
                Err(_) => return Err(arity()),
            },
            "GET" => match <[Bytes; 1]>::try_from(args) {
                Ok([key]) => Command::Get(key),
                Err(_) => return Err(arity()),
            },
            "TTL" => match <[Bytes; 1]>::try_from(args) {
                Ok([key]) => Command::Ttl(key),
                Err(_) => return Err(arity()),
            },
            "INCR" => match <[Bytes; 1]>::try_from(args) {
                Ok([key]) => Command::Incr(key),
                Err(_) => return Err(arity()),
            },
            "EXPIRE" => match <[Bytes; 2]>::try_from(args) {
                Ok([key, secs]) => Command::Expire {
                    key,
                    seconds: parse_i64(&secs)?,
                },
                Err(_) => return Err(arity()),
            },
            "PUBLISH" => match <[Bytes; 2]>::try_from(args) {
                Ok([channel, message]) => Command::Publish { channel, message },
                Err(_) => return Err(arity()),
            },
            "DEL" | "EXISTS" | "SUBSCRIBE" => {
                if args.is_empty() {
                    return Err(arity());
                }
                match name.as_str() {
                    "DEL" => Command::Del(args),
                    "EXISTS" => Command::Exists(args),
                    _ => Command::Subscribe(args),
                }
            }
            "SET" => parse_set(args).map_err(|e| match e {
                CommandError::WrongArity(_) => arity(),
                other => other,
            })?,
            _ => {
                return Err(CommandError::UnknownCommand(
                    String::from_utf8_lossy(&name_bytes).into_owned(),
                ));
            }
        };
        Ok(cmd)
    }
}

fn parse_set(args: Vec<Bytes>) -> Result<Command, CommandError> {
    if args.len() < 2 {
        return Err(CommandError::WrongArity(String::new()));
    }
    let mut it = args.into_iter();
    let key = it.next().expect("len checked");
    let value = it.next().expect("len checked");
    let mut expire_ms = None;
    let mut condition = None;

    while let Some(opt) = it.next() {
        if opt.eq_ignore_ascii_case(b"EX") || opt.eq_ignore_ascii_case(b"PX") {
            if expire_ms.is_some() {
                return Err(CommandError::Syntax);
            }
            let n = parse_i64(&it.next().ok_or(CommandError::Syntax)?)?;
            if n <= 0 {
                return Err(CommandError::InvalidExpire);
            }
            let n = n as u64; // positive, checked
            let ms = if opt.eq_ignore_ascii_case(b"EX") {
                n.checked_mul(1000).ok_or(CommandError::InvalidExpire)?
            } else {
                n
            };
            expire_ms = Some(ms);
        } else if opt.eq_ignore_ascii_case(b"NX") || opt.eq_ignore_ascii_case(b"XX") {
            if condition.is_some() {
                return Err(CommandError::Syntax);
            }
            condition = Some(if opt.eq_ignore_ascii_case(b"NX") {
                SetCondition::Nx
            } else {
                SetCondition::Xx
            });
        } else {
            return Err(CommandError::Syntax);
        }
    }
    Ok(Command::Set {
        key,
        value,
        expire_ms,
        condition,
    })
}

// Alternative approaches:
// - A table of `(name, arity, handler fn)` like Redis's `redisCommandTable` scales better to
//   200 commands than one big match; arity < 0 means "at least |arity|".
// - Zero-copy: keep the original frame buffer and store `Range<usize>` or `bytes::Bytes`
//   slices instead of `Vec<u8>` per argument.

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(parts: &[&str]) -> Result<Command, CommandError> {
        Command::from_frame(Frame::command(parts))
    }

    fn b(s: &str) -> Bytes {
        s.as_bytes().to_vec()
    }

    #[test]
    fn simple_commands() {
        assert_eq!(cmd(&["PING"]), Ok(Command::Ping(None)));
        assert_eq!(cmd(&["ping", "hi"]), Ok(Command::Ping(Some(b("hi")))));
        assert_eq!(cmd(&["EcHo", "x"]), Ok(Command::Echo(b("x"))));
        assert_eq!(cmd(&["GET", "k"]), Ok(Command::Get(b("k"))));
        assert_eq!(cmd(&["ttl", "k"]), Ok(Command::Ttl(b("k"))));
        assert_eq!(cmd(&["INCR", "n"]), Ok(Command::Incr(b("n"))));
        assert_eq!(
            cmd(&["DEL", "a", "b"]),
            Ok(Command::Del(vec![b("a"), b("b")]))
        );
        assert_eq!(cmd(&["EXISTS", "a"]), Ok(Command::Exists(vec![b("a")])));
        assert_eq!(
            cmd(&["EXPIRE", "k", "-5"]),
            Ok(Command::Expire {
                key: b("k"),
                seconds: -5
            })
        );
        assert_eq!(
            cmd(&["PUBLISH", "ch", "msg"]),
            Ok(Command::Publish {
                channel: b("ch"),
                message: b("msg")
            })
        );
        assert_eq!(
            cmd(&["subscribe", "a", "b"]),
            Ok(Command::Subscribe(vec![b("a"), b("b")]))
        );
    }

    #[test]
    fn set_variants() {
        assert_eq!(
            cmd(&["SET", "k", "v"]),
            Ok(Command::Set {
                key: b("k"),
                value: b("v"),
                expire_ms: None,
                condition: None
            })
        );
        assert_eq!(
            cmd(&["set", "k", "v", "ex", "10"]),
            Ok(Command::Set {
                key: b("k"),
                value: b("v"),
                expire_ms: Some(10_000),
                condition: None
            })
        );
        assert_eq!(
            cmd(&["SET", "k", "v", "NX", "PX", "250"]),
            Ok(Command::Set {
                key: b("k"),
                value: b("v"),
                expire_ms: Some(250),
                condition: Some(SetCondition::Nx)
            })
        );
        assert_eq!(
            cmd(&["SET", "k", "v", "xx"]),
            Ok(Command::Set {
                key: b("k"),
                value: b("v"),
                expire_ms: None,
                condition: Some(SetCondition::Xx)
            })
        );
    }

    #[test]
    fn set_errors() {
        assert_eq!(
            cmd(&["SET", "k"]),
            Err(CommandError::WrongArity("set".into()))
        );
        assert_eq!(cmd(&["SET", "k", "v", "EX"]), Err(CommandError::Syntax));
        assert_eq!(
            cmd(&["SET", "k", "v", "EX", "1", "PX", "5"]),
            Err(CommandError::Syntax)
        );
        assert_eq!(
            cmd(&["SET", "k", "v", "NX", "XX"]),
            Err(CommandError::Syntax)
        );
        assert_eq!(cmd(&["SET", "k", "v", "BOGUS"]), Err(CommandError::Syntax));
        assert_eq!(
            cmd(&["SET", "k", "v", "EX", "ten"]),
            Err(CommandError::NotAnInteger)
        );
        assert_eq!(
            cmd(&["SET", "k", "v", "EX", "0"]),
            Err(CommandError::InvalidExpire)
        );
        assert_eq!(
            cmd(&["SET", "k", "v", "PX", "-1"]),
            Err(CommandError::InvalidExpire)
        );
    }

    #[test]
    fn arity_errors_use_lowercase_name() {
        assert_eq!(cmd(&["GET"]), Err(CommandError::WrongArity("get".into())));
        assert_eq!(
            cmd(&["GeT", "a", "b"]),
            Err(CommandError::WrongArity("get".into()))
        );
        assert_eq!(
            cmd(&["PING", "a", "b"]),
            Err(CommandError::WrongArity("ping".into()))
        );
        assert_eq!(cmd(&["DEL"]), Err(CommandError::WrongArity("del".into())));
        assert_eq!(
            cmd(&["EXPIRE", "k"]),
            Err(CommandError::WrongArity("expire".into()))
        );
        assert_eq!(cmd(&["EXPIRE", "k", "x"]), Err(CommandError::NotAnInteger));
    }

    #[test]
    fn unknown_and_protocol_errors() {
        assert_eq!(
            cmd(&["FLY", "x"]),
            Err(CommandError::UnknownCommand("FLY".into()))
        );
        assert_eq!(
            Command::from_frame(Frame::Integer(1)),
            Err(CommandError::Protocol)
        );
        assert_eq!(
            Command::from_frame(Frame::Array(Some(vec![]))),
            Err(CommandError::Protocol)
        );
        assert_eq!(
            Command::from_frame(Frame::Array(None)),
            Err(CommandError::Protocol)
        );
        assert_eq!(
            Command::from_frame(Frame::Array(Some(vec![
                Frame::bulk("GET"),
                Frame::Integer(1)
            ]))),
            Err(CommandError::Protocol)
        );
    }

    #[test]
    fn error_frames_match_redis_wording() {
        assert_eq!(
            CommandError::WrongArity("get".into()).to_frame(),
            Frame::Error("ERR wrong number of arguments for 'get' command".into())
        );
        assert_eq!(
            CommandError::UnknownCommand("fly".into()).to_frame(),
            Frame::Error("ERR unknown command 'fly'".into())
        );
        assert_eq!(CommandError::Syntax.to_string(), "ERR syntax error");
    }

    #[test]
    fn keys_are_binary_safe() {
        let f = Frame::Array(Some(vec![Frame::bulk("GET"), Frame::bulk(b"\x00\xff")]));
        assert_eq!(Command::from_frame(f), Ok(Command::Get(vec![0x00, 0xff])));
    }
}
