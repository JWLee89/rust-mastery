//! # ex09 — The Redis execution engine: data, expiry, pub/sub (no I/O)
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** implement the *core* of capstone 3 as a pure, synchronous state machine:
//! `Db::execute(client, command, now_ms) -> Frame`. No sockets, no threads, no clock reads.
//! The threaded server and the tokio server will both wrap this same type (behind a `Mutex`
//! or inside a single owner task), which is the point: **keep the core free of I/O**, and
//! the concurrency model becomes a swappable shell.
//!
//! ```text
//!   socket bytes ──Decoder(ex07)──> Frame ──Command::from_frame(ex08)──> Command
//!                                                                          │
//!                    socket <──encode(ex07)── Frame <──Db::execute(ex09)───┘
//! ```
//!
//! Semantics to implement (all match real Redis):
//! - `PING` → `+PONG`, `PING msg` → bulk `msg`; `ECHO msg` → bulk `msg`.
//! - `GET` → bulk value or null. Expired keys are invisible and deleted lazily on access.
//! - `SET` → `+OK`; with `NX`/`XX` returns null bulk if the condition fails. A plain `SET`
//!   clears any previous TTL; `EX`/`PX` set a new one.
//! - `DEL k..` → integer: how many existed. `EXISTS k..` → integer: how many exist
//!   (duplicates count twice).
//! - `EXPIRE k s` → `:1` if the key exists (a non-positive `s` deletes it), `:0` otherwise.
//! - `TTL k` → `:-2` missing, `:-1` no expiry, else remaining seconds **rounded to nearest**
//!   (`(ms + 500) / 1000`).
//! - `INCR k` → missing counts as 0; non-integer value → `-ERR value is not an integer or out
//!   of range`; overflow → `-ERR increment or decrement would overflow`. Keeps the TTL.
//! - `SUBSCRIBE ch..` → for each channel, `["subscribe", ch, <count of this client's
//!   subscriptions>]`; returned as an array of those arrays (a simplification of Redis, which
//!   sends them as separate frames).
//! - `PUBLISH ch msg` → integer: number of receiving clients. Each subscriber gets
//!   `["message", ch, msg]` queued in its mailbox, fetched with `take_messages(client)`.
//!
//! **Concepts:** state machine design, lazy expiry with an injected clock, the entry API,
//! `HashMap<Channel, BTreeSet<ClientId>>` registry, mailboxes as the seam between the core and
//! the network layer.
//!
//! **Hints:**
//! 1. Write `fn live_entry(&mut self, key, now) -> Option<&mut Entry>` that removes an expired
//!    entry and returns `None`. Nearly every command starts with it.
//! 2. Expiry is stored as an absolute deadline `expires_at_ms: Option<u64>`.
//!
//! **Run:** `cargo test -p m15-exercises ex09`

use crate::ex07_resp_parser::Frame;
use crate::ex08_command_parser::{Bytes, Command, SetCondition};
use std::collections::{BTreeSet, HashMap};

pub type ClientId = u64;

#[derive(Debug, Clone)]
struct Entry {
    value: Bytes,
    expires_at_ms: Option<u64>,
}

impl Entry {
    fn is_expired(&self, now_ms: u64) -> bool {
        self.expires_at_ms.is_some_and(|t| now_ms >= t)
    }
}

#[derive(Debug, Default)]
pub struct Db {
    data: HashMap<Bytes, Entry>,
    channels: HashMap<Bytes, BTreeSet<ClientId>>,
    subscriptions: HashMap<ClientId, BTreeSet<Bytes>>,
    mailboxes: HashMap<ClientId, Vec<Frame>>,
}

fn ok() -> Frame {
    Frame::Simple("OK".into())
}

impl Db {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the entry if present and not expired; deletes it if expired (lazy expiry).
    fn live_entry(&mut self, key: &[u8], now_ms: u64) -> Option<&mut Entry> {
        if self.data.get(key).is_some_and(|e| e.is_expired(now_ms)) {
            self.data.remove(key);
            return None;
        }
        self.data.get_mut(key)
    }

    pub fn execute(&mut self, client: ClientId, cmd: Command, now_ms: u64) -> Frame {
        match cmd {
            Command::Ping(None) => Frame::Simple("PONG".into()),
            Command::Ping(Some(msg)) | Command::Echo(msg) => Frame::Bulk(Some(msg)),
            Command::Get(key) => {
                Frame::Bulk(self.live_entry(&key, now_ms).map(|e| e.value.clone()))
            }
            Command::Set {
                key,
                value,
                expire_ms,
                condition,
            } => {
                let exists = self.live_entry(&key, now_ms).is_some();
                let allowed = match condition {
                    None => true,
                    Some(SetCondition::Nx) => !exists,
                    Some(SetCondition::Xx) => exists,
                };
                if !allowed {
                    return Frame::Bulk(None);
                }
                let expires_at_ms = expire_ms.map(|ms| now_ms.saturating_add(ms));
                self.data.insert(
                    key,
                    Entry {
                        value,
                        expires_at_ms,
                    },
                );
                ok()
            }
            Command::Del(keys) => {
                let mut n = 0;
                for k in &keys {
                    // `live_entry` purges an expired key first, so expired keys don't count.
                    if self.live_entry(k, now_ms).is_some() {
                        self.data.remove(k);
                        n += 1;
                    }
                }
                Frame::Integer(n)
            }
            Command::Exists(keys) => {
                let n = keys
                    .iter()
                    .filter(|k| self.live_entry(k, now_ms).is_some())
                    .count();
                Frame::Integer(n as i64)
            }
            Command::Expire { key, seconds } => {
                if self.live_entry(&key, now_ms).is_none() {
                    return Frame::Integer(0);
                }
                if seconds <= 0 {
                    self.data.remove(&key);
                } else if let Some(e) = self.data.get_mut(&key) {
                    let ms = (seconds as u64).saturating_mul(1000);
                    e.expires_at_ms = Some(now_ms.saturating_add(ms));
                }
                Frame::Integer(1)
            }
            Command::Ttl(key) => match self.live_entry(&key, now_ms) {
                None => Frame::Integer(-2),
                Some(Entry {
                    expires_at_ms: None,
                    ..
                }) => Frame::Integer(-1),
                Some(Entry {
                    expires_at_ms: Some(t),
                    ..
                }) => {
                    let remaining = *t - now_ms; // > 0 because the entry is live
                    // Round to nearest second, like Redis: (ttl + 500) / 1000.
                    Frame::Integer((remaining.saturating_add(500) / 1000) as i64)
                }
            },
            Command::Incr(key) => self.incr(key, now_ms),
            Command::Subscribe(chans) => {
                let mine = self.subscriptions.entry(client).or_default();
                let mut replies = Vec::with_capacity(chans.len());
                for ch in chans {
                    mine.insert(ch.clone());
                    self.channels.entry(ch.clone()).or_default().insert(client);
                    replies.push(Frame::Array(Some(vec![
                        Frame::bulk("subscribe"),
                        Frame::Bulk(Some(ch)),
                        Frame::Integer(mine.len() as i64),
                    ])));
                }
                Frame::Array(Some(replies))
            }
            Command::Publish { channel, message } => {
                let Some(subs) = self.channels.get(&channel) else {
                    return Frame::Integer(0);
                };
                for &sub in subs {
                    self.mailboxes
                        .entry(sub)
                        .or_default()
                        .push(Frame::Array(Some(vec![
                            Frame::bulk("message"),
                            Frame::Bulk(Some(channel.clone())),
                            Frame::Bulk(Some(message.clone())),
                        ])));
                }
                Frame::Integer(subs.len() as i64)
            }
        }
    }

    fn incr(&mut self, key: Bytes, now_ms: u64) -> Frame {
        let current = match self.live_entry(&key, now_ms) {
            None => 0,
            Some(e) => match std::str::from_utf8(&e.value)
                .ok()
                .and_then(|s| s.parse::<i64>().ok())
            {
                Some(n) => n,
                None => return Frame::Error("ERR value is not an integer or out of range".into()),
            },
        };
        let Some(next) = current.checked_add(1) else {
            return Frame::Error("ERR increment or decrement would overflow".into());
        };
        let value = next.to_string().into_bytes();
        // Entry API: update in place (keeping the TTL) or insert fresh.
        self.data
            .entry(key)
            .and_modify(|e| e.value = value.clone())
            .or_insert_with(|| Entry {
                value,
                expires_at_ms: None,
            });
        Frame::Integer(next)
    }

    /// Drains messages queued for `client` by `PUBLISH`.
    pub fn take_messages(&mut self, client: ClientId) -> Vec<Frame> {
        self.mailboxes.remove(&client).unwrap_or_default()
    }

    /// Forgets a disconnected client: its subscriptions and pending messages.
    pub fn disconnect(&mut self, client: ClientId) {
        if let Some(chans) = self.subscriptions.remove(&client) {
            for ch in chans {
                if let Some(set) = self.channels.get_mut(&ch) {
                    set.remove(&client);
                    if set.is_empty() {
                        self.channels.remove(&ch);
                    }
                }
            }
        }
        self.mailboxes.remove(&client);
    }

    /// Active expiry: removes every expired key, returns how many. (Real Redis samples 20
    /// random keys with a TTL, 10 times a second, to bound the work per cycle.)
    pub fn purge_expired(&mut self, now_ms: u64) -> usize {
        let before = self.data.len();
        self.data.retain(|_, e| !e.is_expired(now_ms));
        before - self.data.len()
    }

    /// Stored keys including not-yet-purged expired ones.
    pub fn raw_len(&self) -> usize {
        self.data.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(db: &mut Db, parts: &[&str], now: u64) -> Frame {
        let cmd = Command::from_frame(Frame::command(parts)).expect("valid command");
        db.execute(1, cmd, now)
    }

    fn bulk(s: &str) -> Frame {
        Frame::bulk(s)
    }

    const NULL: Frame = Frame::Bulk(None);

    #[test]
    fn ping_echo() {
        let mut db = Db::new();
        assert_eq!(run(&mut db, &["PING"], 0), Frame::Simple("PONG".into()));
        assert_eq!(run(&mut db, &["PING", "yo"], 0), bulk("yo"));
        assert_eq!(run(&mut db, &["ECHO", "hi"], 0), bulk("hi"));
    }

    #[test]
    fn set_get_del_exists() {
        let mut db = Db::new();
        assert_eq!(run(&mut db, &["GET", "k"], 0), NULL);
        assert_eq!(
            run(&mut db, &["SET", "k", "v"], 0),
            Frame::Simple("OK".into())
        );
        assert_eq!(run(&mut db, &["GET", "k"], 0), bulk("v"));
        assert_eq!(
            run(&mut db, &["EXISTS", "k", "k", "nope"], 0),
            Frame::Integer(2)
        );
        assert_eq!(run(&mut db, &["DEL", "k", "nope"], 0), Frame::Integer(1));
        assert_eq!(run(&mut db, &["GET", "k"], 0), NULL);
    }

    #[test]
    fn set_nx_xx() {
        let mut db = Db::new();
        assert_eq!(run(&mut db, &["SET", "k", "1", "XX"], 0), NULL);
        assert_eq!(
            run(&mut db, &["SET", "k", "1", "NX"], 0),
            Frame::Simple("OK".into())
        );
        assert_eq!(run(&mut db, &["SET", "k", "2", "NX"], 0), NULL);
        assert_eq!(
            run(&mut db, &["SET", "k", "3", "XX"], 0),
            Frame::Simple("OK".into())
        );
        assert_eq!(run(&mut db, &["GET", "k"], 0), bulk("3"));
    }

    #[test]
    fn expiry_with_px_and_lazy_delete() {
        let mut db = Db::new();
        run(&mut db, &["SET", "k", "v", "PX", "100"], 1_000);
        assert_eq!(run(&mut db, &["GET", "k"], 1_099), bulk("v"));
        assert_eq!(run(&mut db, &["GET", "k"], 1_100), NULL);
        assert_eq!(db.raw_len(), 0, "GET on an expired key deletes it");
        assert_eq!(
            run(&mut db, &["SET", "k", "v", "NX"], 1_100),
            Frame::Simple("OK".into())
        );
    }

    #[test]
    fn plain_set_clears_ttl() {
        let mut db = Db::new();
        run(&mut db, &["SET", "k", "v", "EX", "5"], 0);
        assert_eq!(run(&mut db, &["TTL", "k"], 0), Frame::Integer(5));
        run(&mut db, &["SET", "k", "w"], 0);
        assert_eq!(run(&mut db, &["TTL", "k"], 0), Frame::Integer(-1));
    }

    #[test]
    fn expire_and_ttl() {
        let mut db = Db::new();
        assert_eq!(run(&mut db, &["TTL", "k"], 0), Frame::Integer(-2));
        assert_eq!(run(&mut db, &["EXPIRE", "k", "10"], 0), Frame::Integer(0));
        run(&mut db, &["SET", "k", "v"], 0);
        assert_eq!(run(&mut db, &["TTL", "k"], 0), Frame::Integer(-1));
        assert_eq!(run(&mut db, &["EXPIRE", "k", "10"], 0), Frame::Integer(1));
        assert_eq!(run(&mut db, &["TTL", "k"], 0), Frame::Integer(10));
        assert_eq!(run(&mut db, &["TTL", "k"], 4_400), Frame::Integer(6)); // 5.6 s -> 6
        assert_eq!(run(&mut db, &["TTL", "k"], 4_600), Frame::Integer(5)); // 5.4 s -> 5
        assert_eq!(run(&mut db, &["TTL", "k"], 10_000), Frame::Integer(-2));
    }

    #[test]
    fn expire_non_positive_deletes() {
        let mut db = Db::new();
        run(&mut db, &["SET", "k", "v"], 0);
        assert_eq!(run(&mut db, &["EXPIRE", "k", "0"], 0), Frame::Integer(1));
        assert_eq!(run(&mut db, &["EXISTS", "k"], 0), Frame::Integer(0));
    }

    #[test]
    fn del_ignores_expired() {
        let mut db = Db::new();
        run(&mut db, &["SET", "a", "1", "PX", "10"], 0);
        run(&mut db, &["SET", "b", "1"], 0);
        assert_eq!(run(&mut db, &["DEL", "a", "b"], 50), Frame::Integer(1));
    }

    #[test]
    fn incr_semantics() {
        let mut db = Db::new();
        assert_eq!(run(&mut db, &["INCR", "n"], 0), Frame::Integer(1));
        assert_eq!(run(&mut db, &["INCR", "n"], 0), Frame::Integer(2));
        assert_eq!(run(&mut db, &["GET", "n"], 0), bulk("2"));
        run(&mut db, &["SET", "s", "abc"], 0);
        assert_eq!(
            run(&mut db, &["INCR", "s"], 0),
            Frame::Error("ERR value is not an integer or out of range".into())
        );
        run(&mut db, &["SET", "m", &i64::MAX.to_string()], 0);
        assert_eq!(
            run(&mut db, &["INCR", "m"], 0),
            Frame::Error("ERR increment or decrement would overflow".into())
        );
    }

    #[test]
    fn incr_keeps_ttl() {
        let mut db = Db::new();
        run(&mut db, &["SET", "n", "5", "EX", "100"], 0);
        assert_eq!(run(&mut db, &["INCR", "n"], 0), Frame::Integer(6));
        assert_eq!(run(&mut db, &["TTL", "n"], 0), Frame::Integer(100));
    }

    #[test]
    fn pubsub_delivers_to_subscribers_only() {
        let mut db = Db::new();
        let sub = |ch: &str| Command::Subscribe(vec![ch.as_bytes().to_vec()]);
        let r = db.execute(
            10,
            Command::Subscribe(vec![b"news".to_vec(), b"tech".to_vec()]),
            0,
        );
        assert_eq!(
            r,
            Frame::Array(Some(vec![
                Frame::Array(Some(vec![
                    bulk("subscribe"),
                    bulk("news"),
                    Frame::Integer(1)
                ])),
                Frame::Array(Some(vec![
                    bulk("subscribe"),
                    bulk("tech"),
                    Frame::Integer(2)
                ])),
            ]))
        );
        db.execute(11, sub("news"), 0);
        let publish = |ch: &str, m: &str| Command::Publish {
            channel: ch.as_bytes().to_vec(),
            message: m.as_bytes().to_vec(),
        };
        assert_eq!(
            db.execute(99, publish("news", "hello"), 0),
            Frame::Integer(2)
        );
        assert_eq!(
            db.execute(99, publish("tech", "rust"), 0),
            Frame::Integer(1)
        );
        assert_eq!(db.execute(99, publish("void", "x"), 0), Frame::Integer(0));

        let msg = |ch: &str, m: &str| Frame::Array(Some(vec![bulk("message"), bulk(ch), bulk(m)]));
        assert_eq!(
            db.take_messages(10),
            vec![msg("news", "hello"), msg("tech", "rust")]
        );
        assert_eq!(db.take_messages(10), vec![]);
        assert_eq!(db.take_messages(11), vec![msg("news", "hello")]);
        assert_eq!(db.take_messages(99), vec![]);
    }

    #[test]
    fn resubscribe_does_not_double_count() {
        let mut db = Db::new();
        db.execute(1, Command::Subscribe(vec![b"a".to_vec()]), 0);
        let r = db.execute(1, Command::Subscribe(vec![b"a".to_vec()]), 0);
        assert_eq!(
            r,
            Frame::Array(Some(vec![Frame::Array(Some(vec![
                bulk("subscribe"),
                bulk("a"),
                Frame::Integer(1)
            ]))]))
        );
        let p = Command::Publish {
            channel: b"a".to_vec(),
            message: b"m".to_vec(),
        };
        assert_eq!(db.execute(2, p, 0), Frame::Integer(1));
    }

    #[test]
    fn disconnect_cleans_up() {
        let mut db = Db::new();
        db.execute(1, Command::Subscribe(vec![b"a".to_vec()]), 0);
        let p = || Command::Publish {
            channel: b"a".to_vec(),
            message: b"m".to_vec(),
        };
        db.execute(2, p(), 0);
        db.disconnect(1);
        assert_eq!(db.take_messages(1), vec![]);
        assert_eq!(db.execute(2, p(), 0), Frame::Integer(0));
    }

    #[test]
    fn purge_expired_active_cleanup() {
        let mut db = Db::new();
        for i in 0..10 {
            let k = format!("k{i}");
            if i % 2 == 0 {
                run(&mut db, &["SET", &k, "v", "PX", "5"], 0);
            } else {
                run(&mut db, &["SET", &k, "v"], 0);
            }
        }
        assert_eq!(db.raw_len(), 10);
        assert_eq!(db.purge_expired(4), 0);
        assert_eq!(db.purge_expired(5), 5);
        assert_eq!(db.raw_len(), 5);
    }
}
