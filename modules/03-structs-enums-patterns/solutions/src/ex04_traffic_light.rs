//! # Exercise 04 — Traffic light state machine (★★)
//!
//! **Goal:** implement a traffic light as an enum-based state machine. Each
//! state carries only the data that makes sense *in that state* (a countdown
//! for the normal phases, nothing for flashing-red fault mode).
//!
//! **Concepts:** enums with data, `self`-consuming transitions
//! (`fn on_event(self, e) -> Self`), matching on a tuple `(state, event)`,
//! guards, or-patterns inside fields (`remaining: 0 | 1`), `matches!`.
//!
//! **Rules:**
//! * Cycle: `Red -> Green -> Yellow -> Red`. A fresh phase starts with its
//!   full duration (`RED_SECS`, `GREEN_SECS`, `YELLOW_SECS`).
//! * `Tick`: if `remaining <= 1`, move to the next phase; otherwise decrement.
//!   `FlashingRed` ignores ticks.
//! * `Fault`: any state -> `FlashingRed`.
//! * `Repair`: `FlashingRed -> Red { remaining: RED_SECS }`; ignored elsewhere.
//! * `PedestrianButton`: while `Green` with more than `PED_GREEN_SECS`
//!   remaining, cut the green down to `PED_GREEN_SECS`. Ignored elsewhere.
//!
//! **Hints (progressive):**
//! 1. `match (self, event) { ... }` and put the most specific arms first.
//! 2. `(_, Event::Fault) => Light::FlashingRed` handles every state in one arm.
//! 3. `(Light::Red { remaining: 0 | 1 }, Event::Tick) => Light::Green { .. }`.
//! 4. A final `(state, _) => state` arm handles "ignored" events. Is that
//!    a good idea? (See the README's section on wildcards and exhaustiveness.)
//!
//! **Run:** `cargo test -p m03-exercises ex04`

pub const RED_SECS: u32 = 30;
pub const GREEN_SECS: u32 = 25;
pub const YELLOW_SECS: u32 = 5;
pub const PED_GREEN_SECS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Red { remaining: u32 },
    Green { remaining: u32 },
    Yellow { remaining: u32 },
    FlashingRed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Tick,
    Fault,
    Repair,
    PedestrianButton,
}

impl Light {
    /// A fresh light starts at the beginning of the red phase.
    pub fn new() -> Self {
        Light::Red {
            remaining: RED_SECS,
        }
    }

    /// Pure transition function: consumes the old state, returns the new one.
    /// Because `Light` is `Copy` this is as cheap as passing a `u64`.
    pub fn on_event(self, event: Event) -> Light {
        use Event::*;
        use Light::*;
        match (self, event) {
            // Global rule first: faults win from every state.
            (_, Fault) => FlashingRed,
            (FlashingRed, Repair) => Red {
                remaining: RED_SECS,
            },

            // Phase transitions when the countdown runs out. Or-pattern inside
            // a field: `remaining: 0 | 1` (0 is defensive; `new` never makes it).
            (Red { remaining: 0 | 1 }, Tick) => Green {
                remaining: GREEN_SECS,
            },
            (Green { remaining: 0 | 1 }, Tick) => Yellow {
                remaining: YELLOW_SECS,
            },
            (Yellow { remaining: 0 | 1 }, Tick) => Red {
                remaining: RED_SECS,
            },

            // Plain countdown.
            (Red { remaining }, Tick) => Red {
                remaining: remaining - 1,
            },
            (Green { remaining }, Tick) => Green {
                remaining: remaining - 1,
            },
            (Yellow { remaining }, Tick) => Yellow {
                remaining: remaining - 1,
            },

            // Guard: only shorten a long green.
            (Green { remaining }, PedestrianButton) if remaining > PED_GREEN_SECS => Green {
                remaining: PED_GREEN_SECS,
            },

            // Everything else is explicitly "no change". We list the cases
            // instead of a catch-all `(s, _) => s` so that adding a new Event
            // or Light variant later produces a compile error (E0004) here,
            // forcing us to decide what it means.
            (FlashingRed, Tick | PedestrianButton)
            | (Red { .. } | Green { .. } | Yellow { .. }, Repair)
            | (Red { .. } | Green { .. } | Yellow { .. }, PedestrianButton) => self,
        }
    }

    pub fn color(&self) -> &'static str {
        match self {
            Light::Red { .. } => "red",
            Light::Green { .. } => "green",
            Light::Yellow { .. } => "yellow",
            Light::FlashingRed => "flashing red",
        }
    }

    /// Pedestrians may cross only on a (normal, non-fault) red.
    pub fn can_cross(&self) -> bool {
        matches!(self, Light::Red { .. })
    }
}

impl Default for Light {
    fn default() -> Self {
        Self::new()
    }
}

/// Feed every event in order, starting from `start`.
pub fn run(start: Light, events: &[Event]) -> Light {
    let mut light = start;
    for &e in events {
        light = light.on_event(e);
    }
    light
    // Alternative (Module 05): events.iter().fold(start, |l, &e| l.on_event(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticks(n: usize) -> Vec<Event> {
        vec![Event::Tick; n]
    }

    #[test]
    fn starts_red_and_default_matches_new() {
        assert_eq!(
            Light::new(),
            Light::Red {
                remaining: RED_SECS
            }
        );
        assert_eq!(Light::default(), Light::new());
    }

    #[test]
    fn tick_counts_down() {
        assert_eq!(
            Light::new().on_event(Event::Tick),
            Light::Red {
                remaining: RED_SECS - 1
            }
        );
    }

    #[test]
    fn full_cycle() {
        let l = run(Light::new(), &ticks(RED_SECS as usize));
        assert_eq!(
            l,
            Light::Green {
                remaining: GREEN_SECS
            }
        );
        let l = run(l, &ticks(GREEN_SECS as usize));
        assert_eq!(
            l,
            Light::Yellow {
                remaining: YELLOW_SECS
            }
        );
        let l = run(l, &ticks(YELLOW_SECS as usize));
        assert_eq!(l, Light::new());
    }

    #[test]
    fn zero_remaining_still_advances() {
        assert_eq!(
            Light::Yellow { remaining: 0 }.on_event(Event::Tick),
            Light::Red {
                remaining: RED_SECS
            }
        );
    }

    #[test]
    fn fault_from_any_state() {
        for l in [
            Light::new(),
            Light::Green { remaining: 3 },
            Light::Yellow { remaining: 1 },
            Light::FlashingRed,
        ] {
            assert_eq!(l.on_event(Event::Fault), Light::FlashingRed);
        }
    }

    #[test]
    fn flashing_ignores_ticks_and_button_until_repair() {
        let l = run(
            Light::FlashingRed,
            &[Event::Tick, Event::PedestrianButton, Event::Tick],
        );
        assert_eq!(l, Light::FlashingRed);
        assert_eq!(l.on_event(Event::Repair), Light::new());
    }

    #[test]
    fn repair_ignored_when_not_faulted() {
        let g = Light::Green { remaining: 7 };
        assert_eq!(g.on_event(Event::Repair), g);
    }

    #[test]
    fn pedestrian_button_shortens_long_green_only() {
        assert_eq!(
            Light::Green { remaining: 20 }.on_event(Event::PedestrianButton),
            Light::Green {
                remaining: PED_GREEN_SECS
            }
        );
        assert_eq!(
            Light::Green { remaining: 3 }.on_event(Event::PedestrianButton),
            Light::Green { remaining: 3 }
        );
        assert_eq!(
            Light::Green {
                remaining: PED_GREEN_SECS
            }
            .on_event(Event::PedestrianButton),
            Light::Green {
                remaining: PED_GREEN_SECS
            }
        );
        assert_eq!(
            Light::Red { remaining: 9 }.on_event(Event::PedestrianButton),
            Light::Red { remaining: 9 }
        );
    }

    #[test]
    fn colors_and_crossing() {
        assert_eq!(Light::new().color(), "red");
        assert_eq!(Light::Green { remaining: 1 }.color(), "green");
        assert_eq!(Light::Yellow { remaining: 1 }.color(), "yellow");
        assert_eq!(Light::FlashingRed.color(), "flashing red");
        assert!(Light::new().can_cross());
        assert!(!Light::Green { remaining: 1 }.can_cross());
        assert!(!Light::FlashingRed.can_cross());
    }

    #[test]
    fn run_with_no_events_is_identity() {
        assert_eq!(
            run(Light::Yellow { remaining: 2 }, &[]),
            Light::Yellow { remaining: 2 }
        );
    }
}
