use serde::{Deserialize, Serialize};

pub use crate::core::BhaiEnergy;
pub use sharebhai_island_model::BhaiState;

pub const REACTION_HOLD_MS: u64 = 1200;
pub const DAY_MS: i64 = 24 * 60 * 60 * 1000;
pub const BLINK_MIN_MS: f64 = 4000.0;
pub const BLINK_MAX_MS: f64 = 9000.0;

pub const BHAI_STATES: [BhaiState; 10] = [
    BhaiState::Rest,
    BhaiState::Blink,
    BhaiState::Glance,
    BhaiState::Listening,
    BhaiState::Busy,
    BhaiState::Surprised,
    BhaiState::Happy,
    BhaiState::Wink,
    BhaiState::Worried,
    BhaiState::Sleepy,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BhaiGlow {
    Electric,
    Ok,
    Bad,
    Dim,
}

pub const fn bhai_glow(state: BhaiState) -> BhaiGlow {
    match state {
        BhaiState::Rest
        | BhaiState::Blink
        | BhaiState::Glance
        | BhaiState::Listening
        | BhaiState::Busy
        | BhaiState::Surprised => BhaiGlow::Electric,
        BhaiState::Happy | BhaiState::Wink => BhaiGlow::Ok,
        BhaiState::Worried => BhaiGlow::Bad,
        BhaiState::Sleepy => BhaiGlow::Dim,
    }
}

pub const fn bhai_label(state: BhaiState) -> &'static str {
    match state {
        BhaiState::Rest => "Rest",
        BhaiState::Blink => "Blink",
        BhaiState::Glance => "Glance",
        BhaiState::Listening => "Listening",
        BhaiState::Busy => "Busy",
        BhaiState::Surprised => "Surprised",
        BhaiState::Happy => "Happy",
        BhaiState::Wink => "Wink",
        BhaiState::Worried => "Worried",
        BhaiState::Sleepy => "Sleepy",
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BhaiFlags {
    #[serde(default)]
    pub error: bool,
    #[serde(default)]
    pub surprised: bool,
    #[serde(default)]
    pub busy: bool,
    #[serde(default)]
    pub happy: bool,
    #[serde(default)]
    pub wink: bool,
    #[serde(default)]
    pub glance: bool,
    #[serde(default)]
    pub listening: bool,
    pub phone_connected: bool,
    pub sharing_on: bool,
}

pub fn resolve_bhai(flags: BhaiFlags) -> BhaiState {
    if flags.error {
        BhaiState::Worried
    } else if flags.surprised {
        BhaiState::Surprised
    } else if flags.busy {
        BhaiState::Busy
    } else if flags.wink {
        BhaiState::Wink
    } else if flags.happy {
        BhaiState::Happy
    } else if flags.glance {
        BhaiState::Glance
    } else if flags.listening {
        BhaiState::Listening
    } else if flags.phone_connected && flags.sharing_on {
        BhaiState::Rest
    } else {
        BhaiState::Sleepy
    }
}

pub fn next_blink_delay(rand: f64) -> f64 {
    BLINK_MIN_MS + rand * (BLINK_MAX_MS - BLINK_MIN_MS)
}

pub fn may_wink(last_wink_at: Option<i64>, previous: Option<BhaiState>, now: i64) -> bool {
    if previous == Some(BhaiState::Wink) {
        return false;
    }
    last_wink_at.is_none_or(|at| now - at >= DAY_MS)
}

pub fn apply_energy(state: BhaiState, energy: BhaiEnergy, reduced_motion: bool) -> BhaiState {
    let level = if reduced_motion {
        BhaiEnergy::Still
    } else {
        energy
    };
    if level == BhaiEnergy::Lively {
        return state;
    }
    match state {
        BhaiState::Glance => BhaiState::Rest,
        BhaiState::Wink => BhaiState::Happy,
        BhaiState::Blink if level == BhaiEnergy::Still => BhaiState::Rest,
        other => other,
    }
}

pub fn should_blink(state: BhaiState, energy: BhaiEnergy, reduced_motion: bool) -> bool {
    state == BhaiState::Rest && !reduced_motion && energy != BhaiEnergy::Still
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};
    use serde_json::json;

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/bhai.json"),
            |f, a| match f {
                "resolveBhai" => out(resolve_bhai(arg(a, 0))),
                "nextBlinkDelay" => out(next_blink_delay(arg(a, 0))),
                "shouldBlink" => out(should_blink(arg(a, 0), arg(a, 1), arg(a, 2))),
                "mayWink" => out(may_wink(arg(a, 0), arg(a, 1), arg(a, 2))),
                "applyEnergy" => out(apply_energy(arg(a, 0), arg(a, 1), arg(a, 2))),
                "bhaiGlow" => out(bhai_glow(arg(a, 0))),
                "bhaiLabel" => out(bhai_label(arg(a, 0))),
                "constants" => json!({
                    "reactionHoldMs": REACTION_HOLD_MS,
                    "dayMs": DAY_MS,
                    "blinkMinMs": BLINK_MIN_MS,
                    "blinkMaxMs": BLINK_MAX_MS,
                }),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 90);
    }

    #[test]
    fn every_flag_combination_resolves_to_a_state_that_is_not_blink() {
        for bits in 0u32..512 {
            let flag = |i: u32| bits & (1 << i) != 0;
            let state = resolve_bhai(BhaiFlags {
                error: flag(0),
                surprised: flag(1),
                busy: flag(2),
                happy: flag(3),
                wink: flag(4),
                glance: flag(5),
                listening: flag(6),
                phone_connected: flag(7),
                sharing_on: flag(8),
            });
            assert!(BHAI_STATES.contains(&state));
            assert_ne!(state, BhaiState::Blink);
        }
    }

    #[test]
    fn nothing_but_rest_ever_blinks() {
        for state in BHAI_STATES {
            for energy in [BhaiEnergy::Lively, BhaiEnergy::Calm, BhaiEnergy::Still] {
                for reduced in [false, true] {
                    if state != BhaiState::Rest {
                        assert!(!should_blink(state, energy, reduced));
                    }
                }
            }
        }
    }
}
