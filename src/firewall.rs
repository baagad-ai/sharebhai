//! What Windows Firewall will do with this program, read from its own rules.
//!
//! The signal: when someone answers the "Allow access?" prompt, Windows writes
//! an inbound rule for the program, an allow rule for the profiles ticked, or
//! (on Cancel) a block rule. So after the first LAN listener opens:
//! - a rule that blocks this program on the Private profile: blocked
//! - an allow rule that covers Private: allowed
//! - rules only for other profiles (for example the box for Public ticked but
//!   not Private): blocked for the home network, so it is reported as blocked
//! - no rule yet: pending (the prompt may still be open)
//!
//! It reads the rule list through INetFwPolicy2, the same interface the Windows
//! Defender Firewall control panel uses. It never changes a rule.

use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::Serialize;

pub const PROFILE_DOMAIN: i32 = 0x1;
pub const PROFILE_PRIVATE: i32 = 0x2;
pub const PROFILE_PUBLIC: i32 = 0x4;
pub(crate) const PROFILE_ALL: i32 = 0x7FFF_FFFF;

/// One inbound or outbound firewall rule, reduced to what the decision needs.
#[derive(Clone, Debug)]
pub struct Rule {
    pub app: String,
    pub inbound: bool,
    pub allow: bool,
    pub enabled: bool,
    pub profiles: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleState {
    Allowed,
    Blocked,
    Pending,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    Private,
    Public,
    Domain,
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub state: RuleState,
    pub network: Network,
}

impl Status {
    pub fn unknown() -> Status {
        Status {
            state: RuleState::Unknown,
            network: Network::Unknown,
        }
    }
}

pub(crate) fn same_program(rule_app: &str, exe: &str) -> bool {
    !rule_app.is_empty()
        && rule_app
            .replace('/', "\\")
            .eq_ignore_ascii_case(&exe.replace('/', "\\"))
}

/// Decide from the rule list. `exe` is this program's full path.
pub fn decide(rules: &[Rule], exe: &str) -> RuleState {
    let mine: Vec<&Rule> = rules
        .iter()
        .filter(|r| r.enabled && r.inbound && same_program(&r.app, exe))
        .collect();
    let covers = |r: &&Rule| r.profiles & PROFILE_PRIVATE != 0 || r.profiles == PROFILE_ALL;
    if mine.iter().any(|r| !r.allow && covers(r)) {
        return RuleState::Blocked; // a block rule wins over an allow rule
    }
    if mine.iter().any(|r| r.allow && covers(r)) {
        return RuleState::Allowed;
    }
    if mine.is_empty() {
        RuleState::Pending
    } else {
        RuleState::Blocked
    }
}

pub fn network_of(profiles: i32) -> Network {
    if profiles & PROFILE_PRIVATE != 0 {
        Network::Private
    } else if profiles & PROFILE_DOMAIN != 0 {
        Network::Domain
    } else if profiles & PROFILE_PUBLIC != 0 {
        Network::Public
    } else {
        Network::Unknown
    }
}

/// Debug builds only: SHAREBHAI_TEST_FIREWALL=allowed|blocked|pending|public
/// stands in for the real answer, so every step can be shown without a prompt.
fn simulated() -> Option<Status> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let v = std::env::var("SHAREBHAI_TEST_FIREWALL").ok()?;
    let (mut state, mut network) = match v.trim() {
        "allowed" => (RuleState::Allowed, Network::Private),
        "blocked" => (RuleState::Blocked, Network::Private),
        "pending" => (RuleState::Pending, Network::Private),
        "public" => (RuleState::Pending, Network::Public),
        "public-allowed" => (RuleState::Allowed, Network::Public),
        _ => return None,
    };
    let fixed = SIM_FIXED.load(Ordering::Relaxed);
    if fixed & SIM_FIREWALL != 0 {
        state = RuleState::Allowed;
    }
    if fixed & SIM_NETWORK != 0 {
        network = Network::Private;
    }
    Some(Status { state, network })
}

static SIM_FIXED: AtomicU8 = AtomicU8::new(0);
pub(crate) const SIM_FIREWALL: u8 = 1;
pub(crate) const SIM_NETWORK: u8 = 2;

pub(crate) fn is_simulated() -> bool {
    simulated().is_some()
}

pub(crate) fn simulate_fixed(bit: u8) {
    SIM_FIXED.fetch_or(bit, Ordering::Relaxed);
}

/// The firewall's answer for this program right now.
pub fn status() -> Status {
    if let Some(s) = simulated() {
        return s;
    }
    let Ok(exe) = std::env::current_exe() else {
        return Status::unknown();
    };
    let mut status = read(&exe);
    status.network = current().network;
    status
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Current {
    pub network: Network,
    pub id: Option<String>,
}

pub fn effective(profiles: i32, public_ids: &[String]) -> Current {
    match network_key(public_ids) {
        Some(id) => Current {
            network: Network::Public,
            id: Some(id),
        },
        None => Current {
            network: network_of(profiles),
            id: None,
        },
    }
}

pub fn current() -> Current {
    if let Some(s) = simulated() {
        let id = (s.network == Network::Public && cfg!(debug_assertions))
            .then(|| std::env::var("SHAREBHAI_TEST_NETWORK_ID").ok())
            .flatten()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        return Current {
            network: s.network,
            id,
        };
    }
    effective(read_profiles(), &read_public_ids())
}

pub fn network_key(public_ids: &[String]) -> Option<String> {
    if public_ids.is_empty() {
        return None;
    }
    let mut ids = public_ids.to_vec();
    ids.sort();
    Some(ids.join("+"))
}

#[cfg(windows)]
pub(crate) fn read_public_ids() -> Vec<String> {
    use windows::Win32::Networking::NetworkListManager::{
        INetwork, INetworkListManager, NLM_ENUM_NETWORK_CONNECTED, NLM_NETWORK_CATEGORY_PUBLIC,
        NetworkListManager,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };

    unsafe {
        let inited = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let mut ids = Vec::new();
        if let Ok(list) =
            CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL)
            && let Ok(networks) = list.GetNetworks(NLM_ENUM_NETWORK_CONNECTED)
        {
            loop {
                let mut one: [Option<INetwork>; 1] = [None];
                let mut got = 0u32;
                if networks.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                    break;
                }
                let Some(net) = one[0].take() else { break };
                if net.GetCategory().ok() == Some(NLM_NETWORK_CATEGORY_PUBLIC)
                    && let Ok(id) = net.GetNetworkId()
                {
                    ids.push(format!("{id:?}"));
                }
            }
        }
        if inited {
            CoUninitialize();
        }
        ids
    }
}

#[cfg(not(windows))]
pub(crate) fn read_public_ids() -> Vec<String> {
    Vec::new()
}

#[cfg(windows)]
fn read_profiles() -> i32 {
    use windows::Win32::NetworkManagement::WindowsFirewall::{INetFwPolicy2, NetFwPolicy2};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };

    unsafe {
        let inited = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let profiles =
            CoCreateInstance::<_, INetFwPolicy2>(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)
                .ok()
                .and_then(|p| p.CurrentProfileTypes().ok())
                .unwrap_or(0);
        if inited {
            CoUninitialize();
        }
        profiles
    }
}

#[cfg(not(windows))]
fn read_profiles() -> i32 {
    0
}

#[cfg(windows)]
fn read(exe: &Path) -> Status {
    use windows::Win32::NetworkManagement::WindowsFirewall::{
        INetFwPolicy2, INetFwRule, NET_FW_ACTION_ALLOW, NET_FW_RULE_DIR_IN, NetFwPolicy2,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize, IDispatch,
    };
    use windows::Win32::System::Ole::IEnumVARIANT;
    use windows::Win32::System::Variant::VARIANT;
    use windows::core::Interface;

    let exe_s = exe.to_string_lossy().into_owned();
    // SAFETY: COM calls on this thread, paired init and uninit; every pointer
    // handed over is owned by this function.
    unsafe {
        let inited = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let result = (|| -> Option<Status> {
            let policy: INetFwPolicy2 =
                CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER).ok()?;
            let network = network_of(policy.CurrentProfileTypes().ok()?);
            let rules = policy.Rules().ok()?;
            let en: IEnumVARIANT = rules._NewEnum().ok()?.cast().ok()?;
            let mut mine = Vec::new();
            loop {
                let mut v = [VARIANT::default()];
                let mut got = 0u32;
                let hr = en.Next(&mut v, &mut got);
                if hr.0 != 0 || got == 0 {
                    break;
                }
                let Ok(disp) = IDispatch::try_from(&v[0]) else {
                    continue;
                };
                let Ok(rule) = disp.cast::<INetFwRule>() else {
                    continue;
                };
                let app = rule
                    .ApplicationName()
                    .map(|b| b.to_string())
                    .unwrap_or_default();
                if !same_program(&app, &exe_s) {
                    continue;
                }
                mine.push(Rule {
                    app,
                    inbound: rule.Direction().ok() == Some(NET_FW_RULE_DIR_IN),
                    allow: rule.Action().ok() == Some(NET_FW_ACTION_ALLOW),
                    enabled: rule.Enabled().map(|b| b.as_bool()).unwrap_or(false),
                    profiles: rule.Profiles().unwrap_or(0),
                });
            }
            Some(Status {
                state: decide(&mine, &exe_s),
                network,
            })
        })();
        if inited {
            CoUninitialize();
        }
        result.unwrap_or_else(Status::unknown)
    }
}

#[cfg(not(windows))]
fn read(_exe: &Path) -> Status {
    Status::unknown()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Apps\sharebhai\sharebhai.exe";

    fn rule(allow: bool, profiles: i32) -> Rule {
        Rule {
            app: EXE.to_string(),
            inbound: true,
            allow,
            enabled: true,
            profiles,
        }
    }

    #[test]
    fn no_rule_yet_means_the_prompt_may_still_be_open() {
        assert_eq!(decide(&[], EXE), RuleState::Pending);
        let other = Rule {
            app: r"C:\Other\app.exe".into(),
            ..rule(true, PROFILE_ALL)
        };
        assert_eq!(decide(&[other], EXE), RuleState::Pending);
    }

    #[test]
    fn an_allow_rule_for_private_means_allowed() {
        assert_eq!(
            decide(&[rule(true, PROFILE_PRIVATE)], EXE),
            RuleState::Allowed
        );
        assert_eq!(
            decide(&[rule(true, PROFILE_PRIVATE | PROFILE_PUBLIC)], EXE),
            RuleState::Allowed
        );
        assert_eq!(decide(&[rule(true, PROFILE_ALL)], EXE), RuleState::Allowed);
        // Paths compare without regard to case or slash direction.
        let mut r = rule(true, PROFILE_PRIVATE);
        r.app = "c:/apps/SHAREBHAI/sharebhai.exe".into();
        assert_eq!(decide(&[r], EXE), RuleState::Allowed);
    }

    #[test]
    fn cancelling_the_prompt_leaves_a_block_rule_and_it_wins() {
        assert_eq!(decide(&[rule(false, PROFILE_ALL)], EXE), RuleState::Blocked);
        assert_eq!(
            decide(
                &[rule(true, PROFILE_PRIVATE), rule(false, PROFILE_PRIVATE)],
                EXE
            ),
            RuleState::Blocked
        );
    }

    #[test]
    fn allowing_only_public_still_blocks_the_home_network() {
        assert_eq!(
            decide(&[rule(true, PROFILE_PUBLIC)], EXE),
            RuleState::Blocked
        );
    }

    #[test]
    fn disabled_and_outbound_rules_do_not_count() {
        let mut off = rule(false, PROFILE_ALL);
        off.enabled = false;
        let mut out = rule(false, PROFILE_ALL);
        out.inbound = false;
        assert_eq!(decide(&[off, out], EXE), RuleState::Pending);
    }

    #[cfg(windows)]
    #[test]
    fn the_real_rule_list_can_be_read() {
        // This test program has no rule, so the answer is "pending" (no prompt
        // was ever answered for it); what matters is that the read works.
        let exe = std::env::current_exe().unwrap();
        let s = read(&exe);
        assert_ne!(
            s.state,
            RuleState::Unknown,
            "could not read the firewall rules"
        );
        assert_ne!(s.network, Network::Unknown);
        assert_eq!(s.state, RuleState::Pending);
    }

    #[cfg(windows)]
    #[test]
    fn public_network_ids_from_windows_are_guids_and_agree_with_current() {
        let ids = read_public_ids();
        for id in &ids {
            assert_eq!(id.len(), 36, "{id}");
            assert_eq!(id.matches('-').count(), 4, "{id}");
        }
        let now = current();
        assert_eq!(now.id.is_some(), !ids.is_empty());
        if !ids.is_empty() {
            assert_eq!(now.network, Network::Public);
        }
    }

    #[test]
    fn any_connected_public_network_makes_the_state_public() {
        let mixed = effective(PROFILE_PRIVATE, &["wifi".into()]);
        assert_eq!(mixed.network, Network::Public);
        assert_eq!(mixed.id.as_deref(), Some("wifi"));
        let two = effective(PROFILE_PRIVATE | PROFILE_PUBLIC, &["b".into(), "a".into()]);
        assert_eq!(two.id.as_deref(), Some("a+b"));
    }

    #[test]
    fn no_public_network_keeps_the_profile_kind() {
        assert_eq!(effective(PROFILE_PRIVATE, &[]).network, Network::Private);
        assert_eq!(effective(PROFILE_DOMAIN, &[]).network, Network::Domain);
        assert_eq!(effective(PROFILE_PUBLIC, &[]).network, Network::Public);
        assert_eq!(effective(PROFILE_PUBLIC, &[]).id, None);
        assert_eq!(effective(0, &[]).network, Network::Unknown);
    }

    #[test]
    fn the_network_kind_prefers_private() {
        assert_eq!(network_of(PROFILE_PRIVATE), Network::Private);
        assert_eq!(network_of(PROFILE_PUBLIC), Network::Public);
        assert_eq!(network_of(PROFILE_DOMAIN | PROFILE_PUBLIC), Network::Domain);
        assert_eq!(network_of(0), Network::Unknown);
    }
}
