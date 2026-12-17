use serde::Serialize;

use crate::firewall::{
    PROFILE_ALL, PROFILE_DOMAIN, PROFILE_PRIVATE, PROFILE_PUBLIC, Rule, same_program,
};

pub const ALLOW_FIREWALL: &str = "--allow-firewall";
pub const MAKE_PRIVATE: &str = "--make-private";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task {
    AllowFirewall,
    MakePrivate(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Done,
    Declined,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Narrow { index: usize, profiles: i32 },
    Disable { index: usize },
}

const ERROR_CANCELLED: u32 = 1223;

fn is_guid(s: &str) -> bool {
    s.len() == 36
        && s.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

pub fn parse(args: &[String]) -> Option<Task> {
    match args {
        [a] if a == ALLOW_FIREWALL => Some(Task::AllowFirewall),
        [a, id] if a == MAKE_PRIVATE && is_guid(id) => Some(Task::MakePrivate(id.clone())),
        _ => None,
    }
}

pub fn task_args(task: &Task) -> String {
    match task {
        Task::AllowFirewall => ALLOW_FIREWALL.to_string(),
        Task::MakePrivate(id) => format!("{MAKE_PRIVATE} {id}"),
    }
}

pub fn outcome_of(launch: Result<u32, u32>) -> Outcome {
    match launch {
        Ok(0) => Outcome::Done,
        Err(ERROR_CANCELLED) => Outcome::Declined,
        _ => Outcome::Failed,
    }
}

fn covers_private(r: &Rule) -> bool {
    r.profiles & PROFILE_PRIVATE != 0 || r.profiles == PROFILE_ALL
}

pub fn plan(rules: &[Rule], exe: &str) -> (Vec<Change>, bool) {
    let mine = |r: &Rule| r.enabled && r.inbound && same_program(&r.app, exe) && covers_private(r);
    let changes = rules
        .iter()
        .enumerate()
        .filter(|(_, r)| mine(r) && !r.allow)
        .map(|(index, r)| {
            let rest = if r.profiles == PROFILE_ALL {
                PROFILE_DOMAIN | PROFILE_PUBLIC
            } else {
                r.profiles & !PROFILE_PRIVATE
            };
            if rest == 0 {
                Change::Disable { index }
            } else {
                Change::Narrow {
                    index,
                    profiles: rest,
                }
            }
        })
        .collect();
    let add = !rules.iter().any(|r| mine(r) && r.allow);
    (changes, add)
}

pub fn from_command_line() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    parse(&args).map(|task| run_task(&task))
}

pub fn run_task(task: &Task) -> i32 {
    let done = match task {
        Task::AllowFirewall => std::env::current_exe().is_ok_and(|exe| allow_firewall(&exe)),
        Task::MakePrivate(id) => make_private(id),
    };
    if done { 0 } else { 1 }
}

pub fn request(task: Task) -> Outcome {
    if crate::firewall::is_simulated() {
        return simulated(&task);
    }
    match std::env::current_exe() {
        Ok(exe) => outcome_of(launch_elevated(&exe, &task_args(&task))),
        Err(_) => Outcome::Failed,
    }
}

pub fn make_this_network_private() -> Outcome {
    if crate::firewall::is_simulated() {
        return simulated(&Task::MakePrivate(String::new()));
    }
    match private_target() {
        Some(id) => request(Task::MakePrivate(id)),
        None => Outcome::Failed,
    }
}

fn simulated(task: &Task) -> Outcome {
    let answer = std::env::var("SHAREBHAI_TEST_ELEVATE").unwrap_or_default();
    match answer.trim() {
        "done" => {
            crate::firewall::simulate_fixed(match task {
                Task::AllowFirewall => crate::firewall::SIM_FIREWALL,
                Task::MakePrivate(_) => crate::firewall::SIM_NETWORK,
            });
            Outcome::Done
        }
        "declined" => Outcome::Declined,
        _ => Outcome::Failed,
    }
}

fn private_target() -> Option<String> {
    if let Some(id) = route_network(true) {
        return Some(id);
    }
    if route_network(false).is_some() {
        return None;
    }
    match crate::firewall::read_public_ids().as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

#[cfg(windows)]
fn launch_elevated(exe: &std::path::Path, args: &str) -> Result<u32, u32> {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{
        SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
        ShellExecuteExW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{HSTRING, PCWSTR, w};

    let file = HSTRING::from(exe.as_os_str());
    let params = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: `info` and the strings it points to outlive the call; the
    // process handle it returns is closed below.
    unsafe {
        if let Err(e) = ShellExecuteExW(&mut info) {
            return Err((e.code().0 as u32) & 0xFFFF);
        }
        if info.hProcess.is_invalid() {
            return Err(0);
        }
        let waited = WaitForSingleObject(info.hProcess, 120_000);
        let mut code = 1u32;
        let read = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        if waited != WAIT_OBJECT_0 || read.is_err() {
            return Ok(1);
        }
        Ok(code)
    }
}

#[cfg(not(windows))]
fn launch_elevated(_exe: &std::path::Path, _args: &str) -> Result<u32, u32> {
    Err(0)
}

#[cfg(windows)]
fn route_network(public_only: bool) -> Option<String> {
    use windows::Win32::NetworkManagement::IpHelper::{
        ConvertInterfaceIndexToLuid, ConvertInterfaceLuidToGuid, GetBestInterface,
    };
    use windows::Win32::NetworkManagement::Ndis::NET_LUID_LH;
    use windows::Win32::Networking::NetworkListManager::{
        INetworkConnection, INetworkListManager, NLM_NETWORK_CATEGORY_PUBLIC, NetworkListManager,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::core::GUID;

    // SAFETY: plain IP Helper calls with owned out-parameters, then COM calls
    // on this thread with paired init and uninit.
    unsafe {
        let mut index = 0u32;
        if GetBestInterface(u32::from_ne_bytes([192, 0, 2, 1]), &mut index) != 0 {
            return None;
        }
        let mut luid = NET_LUID_LH::default();
        if ConvertInterfaceIndexToLuid(index, &mut luid).is_err() {
            return None;
        }
        let mut adapter = GUID::zeroed();
        if ConvertInterfaceLuidToGuid(&luid, &mut adapter).is_err() {
            return None;
        }
        let inited = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let found = (|| {
            let list: INetworkListManager =
                CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok()?;
            let conns = list.GetNetworkConnections().ok()?;
            loop {
                let mut one: [Option<INetworkConnection>; 1] = [None];
                let mut got = 0u32;
                if conns.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                    return None;
                }
                let conn = one[0].take()?;
                if conn.GetAdapterId().ok() != Some(adapter) {
                    continue;
                }
                let net = conn.GetNetwork().ok()?;
                if public_only && net.GetCategory().ok() != Some(NLM_NETWORK_CATEGORY_PUBLIC) {
                    return None;
                }
                return net.GetNetworkId().ok().map(|id| format!("{id:?}"));
            }
        })();
        if inited {
            CoUninitialize();
        }
        found
    }
}

#[cfg(not(windows))]
fn route_network(_public_only: bool) -> Option<String> {
    None
}

#[cfg(windows)]
fn make_private(id: &str) -> bool {
    use windows::Win32::Networking::NetworkListManager::{
        INetworkListManager, NLM_NETWORK_CATEGORY_PRIVATE, NetworkListManager,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::core::GUID;

    let Ok(guid) = GUID::try_from(id) else {
        return false;
    };
    // SAFETY: COM calls on this thread with paired init and uninit.
    unsafe {
        let inited = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let done = (|| {
            let list: INetworkListManager =
                CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok()?;
            let net = list.GetNetwork(guid).ok()?;
            if !net.IsConnected().ok()?.as_bool() {
                return None;
            }
            net.SetCategory(NLM_NETWORK_CATEGORY_PRIVATE).ok()
        })()
        .is_some();
        if inited {
            CoUninitialize();
        }
        done
    }
}

#[cfg(not(windows))]
fn make_private(_id: &str) -> bool {
    false
}

#[cfg(windows)]
fn allow_firewall(exe: &std::path::Path) -> bool {
    use windows::Win32::Foundation::VARIANT_FALSE;
    use windows::Win32::Foundation::VARIANT_TRUE;
    use windows::Win32::NetworkManagement::WindowsFirewall::{
        INetFwPolicy2, INetFwRule, NET_FW_ACTION_ALLOW, NET_FW_RULE_DIR_IN, NetFwPolicy2, NetFwRule,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize, IDispatch,
    };
    use windows::Win32::System::Ole::IEnumVARIANT;
    use windows::Win32::System::Variant::VARIANT;
    use windows::core::{BSTR, Interface};

    let exe_s = exe.to_string_lossy().into_owned();
    // SAFETY: COM calls on this thread with paired init and uninit; every
    // interface used is owned by this function.
    unsafe {
        let inited = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let done = (|| -> Option<()> {
            let policy: INetFwPolicy2 =
                CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER).ok()?;
            let rules = policy.Rules().ok()?;
            let en: IEnumVARIANT = rules._NewEnum().ok()?.cast().ok()?;
            let mut handles = Vec::new();
            let mut mine = Vec::new();
            loop {
                let mut v = [VARIANT::default()];
                let mut got = 0u32;
                if en.Next(&mut v, &mut got).0 != 0 || got == 0 {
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
                handles.push(rule);
            }
            let (changes, add) = plan(&mine, &exe_s);
            for change in changes {
                match change {
                    Change::Narrow { index, profiles } => {
                        handles[index].SetProfiles(profiles).ok()?
                    }
                    Change::Disable { index } => handles[index].SetEnabled(VARIANT_FALSE).ok()?,
                }
            }
            if add {
                let rule: INetFwRule =
                    CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER).ok()?;
                rule.SetName(&BSTR::from("sharebhai")).ok()?;
                rule.SetDescription(&BSTR::from(
                    "Lets phones on your Private network reach sharebhai.",
                ))
                .ok()?;
                rule.SetApplicationName(&BSTR::from(exe_s.as_str())).ok()?;
                rule.SetDirection(NET_FW_RULE_DIR_IN).ok()?;
                rule.SetAction(NET_FW_ACTION_ALLOW).ok()?;
                rule.SetProfiles(PROFILE_PRIVATE).ok()?;
                rule.SetEnabled(VARIANT_TRUE).ok()?;
                rules.Add(&rule).ok()?;
            }
            Some(())
        })()
        .is_some();
        if inited {
            CoUninitialize();
        }
        done
    }
}

#[cfg(not(windows))]
fn allow_firewall(_exe: &std::path::Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firewall::{PROFILE_DOMAIN, PROFILE_PRIVATE, PROFILE_PUBLIC, RuleState, decide};

    const EXE: &str = r"C:\Apps\sharebhai\sharebhai.exe";
    const ALL: i32 = 0x7FFF_FFFF;
    const NET: &str = "3F2504E0-4F89-11D3-9A0C-0305E82C3301";

    fn rule(allow: bool, profiles: i32) -> Rule {
        Rule {
            app: EXE.to_string(),
            inbound: true,
            allow,
            enabled: true,
            profiles,
        }
    }

    fn apply(rules: &[Rule]) -> Vec<Rule> {
        let (changes, add) = plan(rules, EXE);
        let mut out = rules.to_vec();
        for c in changes {
            match c {
                Change::Narrow { index, profiles } => out[index].profiles = profiles,
                Change::Disable { index } => out[index].enabled = false,
            }
        }
        if add {
            out.push(rule(true, PROFILE_PRIVATE));
        }
        out
    }

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_the_two_tasks_parse_and_a_network_id_must_be_a_guid() {
        assert_eq!(
            parse(&args(&["--allow-firewall"])),
            Some(Task::AllowFirewall)
        );
        assert_eq!(
            parse(&args(&["--make-private", NET])),
            Some(Task::MakePrivate(NET.into()))
        );
        assert_eq!(parse(&args(&["--make-private", "Wi-Fi\" & calc"])), None);
        assert_eq!(parse(&args(&["--make-private"])), None);
        assert_eq!(parse(&args(&["--allow-firewall", "extra"])), None);
        assert_eq!(parse(&args(&[])), None);
        assert_eq!(parse(&args(&["--no-open"])), None);
    }

    #[test]
    fn task_args_round_trip() {
        for t in [Task::AllowFirewall, Task::MakePrivate(NET.into())] {
            let line = task_args(&t);
            let split: Vec<String> = line.split(' ').map(String::from).collect();
            assert_eq!(parse(&split), Some(t));
        }
    }

    #[test]
    fn a_cancelled_prompt_is_declined_and_only_exit_zero_is_done() {
        assert_eq!(outcome_of(Ok(0)), Outcome::Done);
        assert_eq!(outcome_of(Ok(1)), Outcome::Failed);
        assert_eq!(outcome_of(Err(1223)), Outcome::Declined);
        assert_eq!(outcome_of(Err(5)), Outcome::Failed);
    }

    #[test]
    fn no_rule_adds_one_private_allow_rule() {
        assert_eq!(plan(&[], EXE), (vec![], true));
        assert_eq!(decide(&apply(&[]), EXE), RuleState::Allowed);
    }

    #[test]
    fn an_existing_private_allow_rule_needs_nothing() {
        assert_eq!(plan(&[rule(true, PROFILE_PRIVATE)], EXE), (vec![], false));
    }

    #[test]
    fn a_block_rule_loses_private_but_keeps_blocking_public() {
        let rules = [
            rule(false, ALL),
            rule(false, PROFILE_PRIVATE | PROFILE_PUBLIC),
        ];
        let (changes, add) = plan(&rules, EXE);
        assert_eq!(
            changes,
            vec![
                Change::Narrow {
                    index: 0,
                    profiles: PROFILE_DOMAIN | PROFILE_PUBLIC
                },
                Change::Narrow {
                    index: 1,
                    profiles: PROFILE_PUBLIC
                },
            ]
        );
        assert!(add);
        let after = apply(&rules);
        assert_eq!(decide(&after, EXE), RuleState::Allowed);
        assert!(
            after
                .iter()
                .all(|r| r.allow || r.profiles & PROFILE_PUBLIC != 0)
        );
    }

    #[test]
    fn a_private_only_block_rule_is_turned_off_not_deleted() {
        let (changes, add) = plan(&[rule(false, PROFILE_PRIVATE)], EXE);
        assert_eq!(changes, vec![Change::Disable { index: 0 }]);
        assert!(add);
    }

    #[test]
    fn other_programs_and_public_only_blocks_are_left_alone() {
        let other = Rule {
            app: r"C:\Other\app.exe".into(),
            ..rule(false, ALL)
        };
        let public_block = rule(false, PROFILE_PUBLIC);
        let (changes, add) = plan(&[other, public_block], EXE);
        assert!(changes.is_empty());
        assert!(add);
    }

    #[cfg(windows)]
    #[test]
    fn the_route_network_is_a_connected_network_and_public_only_when_windows_says_so() {
        let any = route_network(false).expect("no network carries the default route");
        assert!(is_guid(&any), "{any}");
        let public = crate::firewall::read_public_ids();
        assert_eq!(route_network(true).is_some(), public.contains(&any));
    }

    #[test]
    fn never_adds_a_public_allow_rule() {
        for rules in [
            vec![],
            vec![rule(false, ALL)],
            vec![rule(true, PROFILE_PUBLIC)],
        ] {
            let after = apply(&rules);
            assert_eq!(decide(&after, EXE), RuleState::Allowed);
            let added = after.len() - rules.len();
            assert!(
                after[after.len() - added..]
                    .iter()
                    .all(|r| r.profiles == PROFILE_PRIVATE)
            );
        }
    }
}
