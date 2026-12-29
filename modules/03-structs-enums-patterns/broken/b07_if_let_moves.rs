//! b07 — E0382: use of partially moved value
//! `if let Some(name) = self.nickname` moves the String out of the struct.
//! Make it compile without `.clone()`.
//! Run: rustc --edition 2024 --crate-type lib broken/b07_if_let_moves.rs
//! Hint: match on a reference (`&self.nickname`) or use `.as_deref()`.

pub struct User {
    pub name: String,
    pub nickname: Option<String>,
}

pub fn greeting(user: User) -> (String, User) {
    let greet = if let Some(nick) = user.nickname {
        format!("hey {nick}")
    } else {
        format!("hello {}", user.name)
    };
    (greet, user)
}
