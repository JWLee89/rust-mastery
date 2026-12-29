//! b06 fixed. `match` must be exhaustive (E0004). Handle the new variant explicitly; do not
//! add `_ =>`, which would also hide the next variant someone adds. (For enums in a public
//! library that *expect* to grow, mark them `#[non_exhaustive]` so downstream crates are
//! forced to write a wildcard arm; inside your own crate, exhaustiveness is your friend.)

use std::collections::HashMap;

pub enum Command {
    Get(String),
    Set(String, i64),
    Incr(String),
}

pub fn execute(db: &mut HashMap<String, i64>, cmd: Command) -> Option<i64> {
    match cmd {
        Command::Get(k) => db.get(&k).copied(),
        Command::Set(k, v) => {
            db.insert(k, v);
            None
        }
        Command::Incr(k) => {
            let v = db.entry(k).or_insert(0);
            *v += 1;
            Some(*v)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incr() {
        let mut db = HashMap::new();
        assert_eq!(execute(&mut db, Command::Incr("n".into())), Some(1));
        assert_eq!(execute(&mut db, Command::Set("n".into(), 10)), None);
        assert_eq!(execute(&mut db, Command::Incr("n".into())), Some(11));
        assert_eq!(execute(&mut db, Command::Get("n".into())), Some(11));
    }
}
