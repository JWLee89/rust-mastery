//! # Exercise 02 — Tuple structs, newtypes, unit structs, struct update (★)
//!
//! **Goal:** use tuple structs as *newtypes* so the compiler stops you from
//! mixing up meters and feet or user ids and order ids; use a unit struct;
//! build configs with `Default` + struct update syntax.
//!
//! **Concepts:** tuple structs (`.0`), the newtype pattern, zero-sized unit
//! structs, manual `impl Default`, `..Default::default()`, `..*base` (struct
//! update moves/copies the *remaining* fields), `bool::then_some`.
//!
//! **Hints (progressive):**
//! 1. 1 foot = 0.3048 m exactly.
//! 2. `UserId::new` should reject 0: `(raw != 0).then_some(UserId(raw))`.
//! 3. `Config { verbose: true, ..Default::default() }`.
//! 4. In `renamed`, all fields except `name` are `Copy`. So `..*base` works
//!    without cloning: struct update only moves the fields you did *not* list.
//!
//! **Run:** `cargo test -p m03-exercises ex02`

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Meters(pub f64);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Feet(pub f64);

impl Meters {
    pub fn to_feet(self) -> Feet {
        todo!()
    }

    pub fn plus(self, other: Meters) -> Meters {
        todo!()
    }
}

impl Feet {
    pub fn to_meters(self) -> Meters {
        todo!()
    }
}

/// A user id that is never 0. The field is private on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UserId(u32);

impl UserId {
    /// `None` for 0.
    pub fn new(raw: u32) -> Option<UserId> {
        todo!()
    }

    pub fn get(self) -> u32 {
        todo!()
    }
}

// TODO: declare a unit struct `Marker` deriving
// Debug, Clone, Copy, PartialEq, Eq, Default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Marker {
    _replace_me_with_a_unit_struct: u8,
}

/// Returns `size_of::<Marker>()`.
pub fn marker_size() -> usize {
    std::mem::size_of::<Marker>()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub name: String,
    pub retries: u32,
    pub timeout_ms: u64,
    pub verbose: bool,
}

/// Defaults: name "app", retries 3, timeout_ms 5000, verbose false.
impl Default for Config {
    fn default() -> Self {
        todo!()
    }
}

/// The default config but verbose.
pub fn verbose_config() -> Config {
    todo!()
}

/// Same as `base` but with a new name, *without* cloning `base.name`.
pub fn renamed(base: &Config, name: &str) -> Config {
    todo!()
}

/// Take ownership of `base`, override `retries`, keep everything else.
pub fn with_retries(base: Config, retries: u32) -> Config {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn meters_to_feet_and_back() {
        let m = Meters(3.048);
        assert!(close(m.to_feet().0, 10.0));
        assert!(close(Feet(1.0).to_meters().0, 0.3048));
        assert!(close(Meters(42.0).to_feet().to_meters().0, 42.0));
    }

    #[test]
    fn meters_plus_meters() {
        assert_eq!(Meters(1.5).plus(Meters(2.0)), Meters(3.5));
        assert!(Meters(1.0) < Meters(2.0));
    }

    #[test]
    fn newtype_has_zero_overhead() {
        assert_eq!(std::mem::size_of::<Meters>(), std::mem::size_of::<f64>());
        assert_eq!(std::mem::size_of::<UserId>(), 4);
    }

    #[test]
    fn user_id_rejects_zero() {
        assert_eq!(UserId::new(0), None);
        assert_eq!(UserId::new(7).map(UserId::get), Some(7));
    }

    #[test]
    fn option_user_id_needs_a_separate_tag_no_niche() {
        // Not a niche! u32 has no invalid bit patterns, so Option<UserId> is 8.
        // (Exercise 13 explores NonZeroU32, which *would* make this 4.)
        assert_eq!(std::mem::size_of::<Option<UserId>>(), 8);
    }

    #[test]
    fn unit_struct_is_zero_sized() {
        assert_eq!(marker_size(), 0);
    }

    #[test]
    fn config_default_values() {
        let c = Config::default();
        assert_eq!(c.name, "app");
        assert_eq!(c.retries, 3);
        assert_eq!(c.timeout_ms, 5_000);
        assert!(!c.verbose);
    }

    #[test]
    fn verbose_config_only_changes_verbose() {
        let v = verbose_config();
        assert!(v.verbose);
        assert_eq!(
            Config {
                verbose: false,
                ..v
            },
            Config::default()
        );
    }

    #[test]
    fn renamed_keeps_other_fields_and_base() {
        let base = Config {
            retries: 9,
            timeout_ms: 1,
            ..Config::default()
        };
        let r = renamed(&base, "worker");
        assert_eq!(r.name, "worker");
        assert_eq!(r.retries, 9);
        assert_eq!(r.timeout_ms, 1);
        assert_eq!(base.name, "app", "base must be untouched");
    }

    #[test]
    fn with_retries_moves_name() {
        let base = Config {
            name: "svc".into(),
            ..Config::default()
        };
        let r = with_retries(base, 10);
        assert_eq!(r.retries, 10);
        assert_eq!(r.name, "svc");
        assert_eq!(r.timeout_ms, 5_000);
    }
}
