use serde::{Deserialize, Serialize};

pub const PUBLIC_CAPSULE: &str = "Public Wi-Fi blocks phones";
pub use sharebhai_island_model::{PUBLIC_ASKS, PUBLIC_BODY, PUBLIC_TITLE};
pub const PUBLIC_RISK: &str =
    "Others on this Wi-Fi can find this PC. New phones still need your OK here.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanFacts {
    pub open: bool,
    pub public_blocked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PresenceState {
    Here,
    Away,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Presence {
    pub state: PresenceState,
    pub label: &'static str,
}

pub fn is_public_blocked(lan: Option<LanFacts>) -> bool {
    lan.is_some_and(|l| !l.open && l.public_blocked)
}

pub fn presence_of(connected: bool, blocked: bool) -> Presence {
    if connected {
        Presence {
            state: PresenceState::Here,
            label: "Here now",
        }
    } else if blocked {
        Presence {
            state: PresenceState::Blocked,
            label: "Can't connect",
        }
    } else {
        Presence {
            state: PresenceState::Away,
            label: "Away",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};
    use serde_json::{Value, json};

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/public.json"),
            |f, a| match f {
                "isPublicBlocked" => {
                    let lan = match &a[0] {
                        Value::Null => None,
                        pc => Some(serde_json::from_value(pc["lan"].clone()).unwrap()),
                    };
                    out(is_public_blocked(lan))
                }
                "presenceOf" => {
                    let connected: Option<bool> = arg(a, 0);
                    out(presence_of(connected.unwrap_or(false), arg(a, 1)))
                }
                "strings" => json!({
                    "capsule": PUBLIC_CAPSULE,
                    "title": PUBLIC_TITLE,
                    "body": PUBLIC_BODY,
                    "asks": PUBLIC_ASKS,
                    "risk": PUBLIC_RISK,
                }),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 11);
    }
}
