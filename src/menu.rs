//! The Explorer right-click entry "Share with sharebhai", and the command line
//! it runs. Everything here is data and rules first (what the registry should
//! hold, how an argument list is read, how arrivals are grouped); one small
//! function writes the data. Only the current user's own hive is touched, under
//! one fixed key, so no admin rights are needed.

use std::path::{Path, PathBuf};

/// The registry key name for the real app and for a test copy.
pub const VERB: &str = "sharebhai";
pub const VERB_DEV: &str = "sharebhai-dev";
pub(crate) const ALLOWED_VERBS: [&str; 2] = [VERB, VERB_DEV];
const LABEL: &str = "Share with sharebhai";
/// Explorer starts the command once per selected file; arrivals closer than
/// this belong to one group.
pub const QUIET_MS: u64 = 600;
const MAX_WAIT_MS: u64 = 5_000;

/// Where an invocation wants the file to go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendTarget {
    All,
    Shelf,
    Device(String),
}

impl SendTarget {
    pub fn parse(s: &str) -> Option<SendTarget> {
        match s {
            "all" => Some(SendTarget::All),
            "shelf" => Some(SendTarget::Shelf),
            id if !id.is_empty()
                && id.len() <= 64
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
            {
                Some(SendTarget::Device(id.to_string()))
            }
            _ => None,
        }
    }

    pub fn arg(&self) -> &str {
        match self {
            SendTarget::All => "all",
            SendTarget::Shelf => "shelf",
            SendTarget::Device(id) => id,
        }
    }
}

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Cli {
    Nothing,
    Send { target: SendTarget, path: PathBuf },
    Pick(Vec<PathBuf>),
    AddPhone,
    UnregisterMenu,
}

/// Read an argument list (with or without the program name first).
pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, String> {
    let args: Vec<String> = args.into_iter().collect();
    for (i, a) in args.iter().enumerate() {
        match a.as_str() {
            "--unregister-menu" => return Ok(Cli::UnregisterMenu),
            "--add-phone" => return Ok(Cli::AddPhone),
            "--pick" => {
                let files = &args[i + 1..];
                if files.is_empty() {
                    return Err("--pick needs at least one file".into());
                }
                if files.iter().any(|f| f.is_empty() || f.starts_with("--")) {
                    return Err("--pick takes files only".into());
                }
                return Ok(Cli::Pick(files.iter().map(PathBuf::from).collect()));
            }
            "--send" => {
                let target = args.get(i + 1).ok_or("--send needs a target and a file")?;
                let path = args.get(i + 2).ok_or("--send needs a file")?;
                let target = SendTarget::parse(target).ok_or("--send: unknown target")?;
                if path.is_empty() || path.starts_with("--") {
                    return Err("--send needs a file".into());
                }
                return Ok(Cli::Send {
                    target,
                    path: PathBuf::from(path),
                });
            }
            _ => {}
        }
    }
    Ok(Cli::Nothing)
}

/// Groups files that arrive one by one (Explorer runs the verb once per file)
/// into one offer per target, once things go quiet.
#[derive(Debug, Default)]
pub struct Batcher {
    groups: Vec<Group>,
}

#[derive(Debug)]
struct Group {
    target: SendTarget,
    paths: Vec<PathBuf>,
    first_ms: u64,
    last_ms: u64,
}

impl Batcher {
    pub fn push(&mut self, target: SendTarget, path: PathBuf, now_ms: u64) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.target == target) {
            if !g.paths.contains(&path) {
                g.paths.push(path);
            }
            g.last_ms = now_ms;
        } else {
            self.groups.push(Group {
                target,
                paths: vec![path],
                first_ms: now_ms,
                last_ms: now_ms,
            });
        }
    }

    /// Groups that have been quiet long enough (or have waited too long).
    pub fn ready(&mut self, now_ms: u64) -> Vec<(SendTarget, Vec<PathBuf>)> {
        let mut out = Vec::new();
        self.groups.retain_mut(|g| {
            let due = now_ms.saturating_sub(g.last_ms) >= QUIET_MS
                || now_ms.saturating_sub(g.first_ms) >= MAX_WAIT_MS;
            if due {
                out.push((g.target.clone(), std::mem::take(&mut g.paths)));
            }
            !due
        });
        out
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
}

/// One registry key and the values to set on it. An empty name is the
/// key's default value.
#[derive(Debug, PartialEq, Eq)]
pub struct RegKey {
    /// Under HKEY_CURRENT_USER.
    pub path: String,
    pub values: Vec<(String, String)>,
    pub dwords: Vec<(String, u32)>,
}

const SEPARATOR_BEFORE: u32 = 0x20;

fn base(verb: &str) -> String {
    format!(r"Software\Classes\*\shell\{verb}")
}

/// A menu label: no control characters, and `&` doubled so it is not read as
/// a keyboard shortcut.
fn label(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('&', "&&")
}

/// The command Explorer runs for one entry.
pub fn command(exe: &Path, target: &SendTarget) -> String {
    format!("\"{}\" --send {} \"%1\"", exe.display(), target.arg())
}

pub fn menu_keys(verb: &str, exe: &Path, devices: &[(String, String)]) -> Vec<RegKey> {
    let root = base(verb);
    let icon = format!("\"{}\",0", exe.display());
    let mut keys = vec![RegKey {
        path: root.clone(),
        values: vec![
            ("MUIVerb".into(), LABEL.into()),
            ("Icon".into(), icon.clone()),
            ("SubCommands".into(), String::new()),
        ],
        dwords: vec![],
    }];
    let mut entry = |order: &str, text: &str, command: String, separated: bool| {
        let key = format!(r"{root}\shell\{order}");
        let dwords = if separated {
            vec![("CommandFlags".to_string(), SEPARATOR_BEFORE)]
        } else {
            vec![]
        };
        keys.push(RegKey {
            path: key.clone(),
            values: vec![
                ("MUIVerb".to_string(), label(text)),
                ("Icon".to_string(), icon.clone()),
            ],
            dwords,
        });
        keys.push(RegKey {
            path: format!(r"{key}\command"),
            values: vec![(String::new(), command)],
            dwords: vec![],
        });
    };
    if devices.is_empty() {
        entry(
            "10-add",
            "Add a phone\u{2026}",
            format!("\"{}\" --add-phone", exe.display()),
            false,
        );
    } else {
        for (n, (id, name)) in devices.iter().enumerate() {
            if let Some(t) = SendTarget::parse(id) {
                entry(&format!("1{n:03}-device"), name, command(exe, &t), false);
            }
        }
        if devices.len() > 1 {
            entry(
                "50-all",
                "All phones",
                command(exe, &SendTarget::All),
                false,
            );
        }
    }
    entry(
        "90-shelf",
        "Keep on the island shelf",
        command(exe, &SendTarget::Shelf),
        true,
    );
    keys
}

pub const SENDTO_ARGUMENTS: &str = "--pick";

pub fn sendto_file_name(verb: &str) -> Result<String, String> {
    check_verb(verb)?;
    Ok(if verb == VERB {
        "sharebhai.lnk".to_string()
    } else {
        "sharebhai (test).lnk".to_string()
    })
}

fn check_verb(verb: &str) -> Result<(), String> {
    if ALLOWED_VERBS.contains(&verb) {
        Ok(())
    } else {
        Err(format!("refusing to touch the key \"{verb}\""))
    }
}

/// Replace the menu: remove the old keys, write the new ones.
pub fn write_menu(verb: &str, keys: &[RegKey]) -> Result<(), String> {
    check_verb(verb)?;
    let root = base(verb);
    if keys.iter().any(|k| !k.path.starts_with(&root)) {
        return Err("a key is outside the menu's own".into());
    }
    #[cfg(windows)]
    {
        win::delete_tree(&root)?;
        for k in keys {
            win::write_key(&k.path, &k.values)?;
            for (name, data) in &k.dwords {
                win::write_dword(&k.path, name, *data)?;
            }
        }
        win::notify_associations_changed();
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

/// Remove the menu's keys (and nothing else).
pub fn remove_menu(verb: &str) -> Result<(), String> {
    check_verb(verb)?;
    #[cfg(windows)]
    {
        win::delete_tree(&base(verb))?;
        win::notify_associations_changed();
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

/// Put the Send to shortcut in the user's Send to folder, replacing this
/// build's own earlier one.
pub fn write_sendto(verb: &str, exe: &Path) -> Result<(), String> {
    let name = sendto_file_name(verb)?;
    #[cfg(windows)]
    {
        win::write_sendto_link(&name, exe)
    }
    #[cfg(not(windows))]
    {
        let _ = (name, exe);
        Ok(())
    }
}

/// Remove this build's Send to shortcut (and nothing else).
pub fn remove_sendto(verb: &str) -> Result<(), String> {
    let name = sendto_file_name(verb)?;
    #[cfg(windows)]
    {
        win::remove_sendto_link(&name)
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        Ok(())
    }
}

#[cfg(windows)]
pub(crate) mod win {
    use std::path::{Path, PathBuf};

    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize, IPersistFile,
    };
    use windows::Win32::UI::Shell::{
        FOLDERID_SendTo, IShellLinkW, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNF_FLUSH,
        SHCNF_IDLIST, SHChangeNotify, SHGetKnownFolderPath, ShellLink,
    };
    use windows::core::Interface;

    use super::SENDTO_ARGUMENTS;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
        RRF_RT_REG_DWORD, RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteTreeW,
        RegGetValueW, RegSetValueExW,
    };

    pub fn read_dword(path: &str, name: &str) -> Option<u32> {
        let mut data = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: `data` and `size` describe the same four writable bytes.
        let r = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(path),
                &HSTRING::from(name),
                RRF_RT_REG_DWORD,
                None,
                Some((&mut data as *mut u32).cast()),
                Some(&mut size),
            )
        };
        (r == ERROR_SUCCESS).then_some(data)
    }

    pub fn write_dword(path: &str, name: &str, data: u32) -> Result<(), String> {
        let mut key = HKEY::default();
        // SAFETY: valid strings; `key` is closed below.
        let r = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(path),
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut key,
                None,
            )
        };
        if r != ERROR_SUCCESS {
            return Err(format!("could not create {path}: error {}", r.0));
        }
        // SAFETY: the byte view covers the four bytes of `data`; `key` was opened above.
        let r = unsafe {
            let r = RegSetValueExW(
                key,
                &HSTRING::from(name),
                None,
                REG_DWORD,
                Some(&data.to_le_bytes()),
            );
            let _ = RegCloseKey(key);
            r
        };
        if r == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("could not set {name} on {path}: error {}", r.0))
        }
    }

    pub fn delete_value(path: &str, name: &str) -> Result<(), String> {
        // SAFETY: both are valid wide strings for the call.
        let r = unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(path),
                &HSTRING::from(name),
            )
        };
        if r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!(
                "could not remove {name} from {path}: error {}",
                r.0
            ))
        }
    }
    use windows::core::HSTRING;

    pub fn notify_associations_changed() {
        // SAFETY: SHCNE_ASSOCCHANGED takes no item pointers.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST | SHCNF_FLUSH, None, None) };
    }

    fn sendto_dir() -> Result<PathBuf, String> {
        // SAFETY: the returned buffer is copied, then freed with CoTaskMemFree.
        unsafe {
            let p = SHGetKnownFolderPath(&FOLDERID_SendTo, KF_FLAG_DEFAULT, None)
                .map_err(|e| format!("could not find the Send to folder: {e}"))?;
            let s = p.to_string();
            CoTaskMemFree(Some(p.0 as *const _));
            s.map(PathBuf::from)
                .map_err(|e| format!("the Send to folder path is not valid: {e}"))
        }
    }

    pub fn write_sendto_link(file_name: &str, exe: &Path) -> Result<(), String> {
        let target = sendto_dir()?.join(file_name);
        // SAFETY: COM is initialised on this thread for the calls below and
        // released after them; every string outlives its call.
        unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let result = (|| -> windows::core::Result<()> {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                let exe_w = HSTRING::from(exe.as_os_str());
                link.SetPath(&exe_w)?;
                link.SetArguments(&HSTRING::from(SENDTO_ARGUMENTS))?;
                link.SetIconLocation(&exe_w, 0)?;
                link.SetDescription(&HSTRING::from("Send to sharebhai"))?;
                if let Some(dir) = exe.parent() {
                    link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
                }
                let file: IPersistFile = link.cast()?;
                file.Save(&HSTRING::from(target.as_os_str()), true)
            })();
            if init.is_ok() {
                CoUninitialize();
            }
            result.map_err(|e| format!("could not write the Send to shortcut: {e}"))
        }
    }

    pub fn remove_sendto_link(file_name: &str) -> Result<(), String> {
        let target = sendto_dir()?.join(file_name);
        match std::fs::remove_file(&target) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("could not remove the Send to shortcut: {e}")),
        }
    }

    pub fn delete_tree(path: &str) -> Result<(), String> {
        // SAFETY: the path is a valid wide string for the call.
        let r = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(path)) };
        if r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("could not remove {path}: error {}", r.0))
        }
    }

    pub fn write_key(path: &str, values: &[(String, String)]) -> Result<(), String> {
        let mut key = HKEY::default();
        // SAFETY: valid strings; `key` is closed below.
        let r = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(path),
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut key,
                None,
            )
        };
        if r != ERROR_SUCCESS {
            return Err(format!("could not create {path}: error {}", r.0));
        }
        let mut result = Ok(());
        for (name, data) in values {
            let wide: Vec<u16> = data.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: the byte view covers exactly `wide`, which outlives the call.
            let bytes =
                unsafe { std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2) };
            let r = unsafe {
                RegSetValueExW(
                    key,
                    &HSTRING::from(name.as_str()),
                    None,
                    REG_SZ,
                    Some(bytes),
                )
            };
            if r != ERROR_SUCCESS {
                result = Err(format!("could not set {name} on {path}: error {}", r.0));
                break;
            }
        }
        // SAFETY: `key` was opened above.
        let _ = unsafe { RegCloseKey(key) };
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe() -> PathBuf {
        PathBuf::from(r"C:\Program Files\sharebhai\sharebhai.exe")
    }

    #[test]
    fn reads_the_send_command_line() {
        let a = |v: &[&str]| parse_args(v.iter().map(|s| s.to_string()));
        assert_eq!(
            a(&["sharebhai.exe", "--send", "all", r"C:\a b\photo.jpg"]).unwrap(),
            Cli::Send {
                target: SendTarget::All,
                path: PathBuf::from(r"C:\a b\photo.jpg")
            }
        );
        assert_eq!(
            a(&["--send", "dev_1-x", "f.txt"]).unwrap(),
            Cli::Send {
                target: SendTarget::Device("dev_1-x".into()),
                path: PathBuf::from("f.txt")
            }
        );
        assert!(matches!(
            a(&["--send", "shelf", "f.txt"]).unwrap(),
            Cli::Send {
                target: SendTarget::Shelf,
                ..
            }
        ));
        assert_eq!(a(&["--unregister-menu"]).unwrap(), Cli::UnregisterMenu);
        assert_eq!(a(&["--add-phone"]).unwrap(), Cli::AddPhone);
        assert_eq!(a(&["sharebhai.exe", "--add-phone"]).unwrap(), Cli::AddPhone);
        assert_eq!(a(&["sharebhai.exe"]).unwrap(), Cli::Nothing);
        assert_eq!(a(&[]).unwrap(), Cli::Nothing);
        assert!(a(&["--send"]).is_err());
        assert!(a(&["--send", "all"]).is_err());
        assert!(a(&["--send", "all", "--unregister-menu"]).is_err());
        assert!(a(&["--send", "bad id!", "f"]).is_err());
        assert!(a(&["--send", "", "f"]).is_err());
    }

    #[test]
    fn reads_the_pick_command_line() {
        let a = |v: &[&str]| parse_args(v.iter().map(|s| s.to_string()));
        assert_eq!(
            a(&[
                "sharebhai.exe",
                "--pick",
                r"C:\a b\one.jpg",
                "two.png",
                "dir/three"
            ])
            .unwrap(),
            Cli::Pick(vec![
                PathBuf::from(r"C:\a b\one.jpg"),
                PathBuf::from("two.png"),
                PathBuf::from("dir/three"),
            ])
        );
        assert_eq!(
            a(&["--pick", "only.txt"]).unwrap(),
            Cli::Pick(vec![PathBuf::from("only.txt")])
        );
        assert!(a(&["--pick"]).is_err());
        assert!(a(&["sharebhai.exe", "--pick"]).is_err());
        assert!(a(&["--pick", "a.txt", "--unregister-menu"]).is_err());
        assert!(a(&["--pick", "a.txt", "--send", "all", "b"]).is_err());
        assert!(a(&["--pick", ""]).is_err());
    }

    #[test]
    fn the_menu_lists_every_paired_device() {
        let devices = vec![
            ("abc-1".to_string(), "Priya's iPhone".to_string()),
            ("def_2".to_string(), "Pixel & Co\t8".to_string()),
        ];
        let keys = menu_keys(VERB_DEV, &exe(), &devices);
        let root = r"Software\Classes\*\shell\sharebhai-dev";
        assert_eq!(keys[0].path, root);
        let v = &keys[0].values;
        assert!(v.contains(&("MUIVerb".into(), "Share with sharebhai".into())));
        assert!(v.contains(&("SubCommands".into(), String::new())));
        assert!(
            v.iter()
                .any(|(k, d)| k == "Icon" && d.starts_with("\"C:\\Program Files"))
        );
        let entries = entries(&keys);
        let names: Vec<&str> = entries.iter().map(|k| k.values[0].1.as_str()).collect();
        assert_eq!(
            names,
            [
                "Priya's iPhone",
                "Pixel && Co8",
                "All phones",
                "Keep on the island shelf"
            ]
        );
        let cmds = commands(&keys);
        assert!(cmds[0].contains("--send abc-1 "));
        assert!(cmds[1].contains("--send def_2 "));
        assert_eq!(
            cmds[2],
            "\"C:\\Program Files\\sharebhai\\sharebhai.exe\" --send all \"%1\""
        );
        assert!(cmds[3].contains("--send shelf "));
        assert!(
            entries.iter().all(|k| k.values.contains(&(
                "Icon".to_string(),
                "\"C:\\Program Files\\sharebhai\\sharebhai.exe\",0".to_string()
            ))),
            "every entry carries the app icon"
        );
        assert!(keys.iter().all(|k| k.path.starts_with(root)));
        let order: Vec<&str> = entries
            .iter()
            .map(|k| k.path.rsplit('\\').next().unwrap())
            .collect();
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(order, sorted);
        let separated: Vec<&str> = entries
            .iter()
            .filter(|k| k.dwords == [("CommandFlags".to_string(), SEPARATOR_BEFORE)])
            .map(|k| k.values[0].1.as_str())
            .collect();
        assert_eq!(separated, ["Keep on the island shelf"]);
    }

    #[test]
    fn one_phone_is_listed_by_name_without_an_all_entry() {
        let keys = menu_keys(VERB, &exe(), &[("abc-1".into(), "Pixel 8".into())]);
        assert_eq!(entry_names(&keys), ["Pixel 8", "Keep on the island shelf"]);
    }

    #[test]
    fn with_no_phone_the_menu_offers_adding_one_then_the_shelf() {
        let keys = menu_keys(VERB, &exe(), &[]);
        assert_eq!(
            entry_names(&keys),
            ["Add a phone\u{2026}", "Keep on the island shelf"]
        );
        let cmds = commands(&keys);
        assert_eq!(
            cmds[0],
            "\"C:\\Program Files\\sharebhai\\sharebhai.exe\" --add-phone"
        );
        assert!(cmds[1].contains("--send shelf "));
        let separated = entries(&keys)
            .iter()
            .filter(|k| !k.dwords.is_empty())
            .count();
        assert_eq!(separated, 1);
    }

    #[test]
    fn the_send_to_shortcut_is_named_from_the_verb_so_a_test_copy_cannot_touch_the_real_one() {
        assert_eq!(sendto_file_name(VERB).unwrap(), "sharebhai.lnk");
        assert_eq!(sendto_file_name(VERB_DEV).unwrap(), "sharebhai (test).lnk");
        assert!(sendto_file_name("Other").is_err());
        assert!(sendto_file_name("..\\x").is_err());
        assert_eq!(SENDTO_ARGUMENTS, "--pick");
    }

    fn entries(keys: &[RegKey]) -> Vec<&RegKey> {
        keys.iter()
            .filter(|k| !k.path.ends_with("command"))
            .skip(1)
            .collect()
    }

    fn entry_names(keys: &[RegKey]) -> Vec<&str> {
        entries(keys)
            .iter()
            .map(|k| k.values[0].1.as_str())
            .collect()
    }

    fn commands(keys: &[RegKey]) -> Vec<&str> {
        keys.iter()
            .filter(|k| k.path.ends_with("command"))
            .map(|k| k.values[0].1.as_str())
            .collect()
    }

    #[test]
    fn a_device_id_that_is_not_url_safe_is_left_out() {
        let devices = vec![("a b\" & calc".to_string(), "Evil".to_string())];
        let keys = menu_keys(VERB, &exe(), &devices);
        assert!(
            keys.iter()
                .all(|k| k.values.iter().all(|(_, d)| !d.contains("calc")))
        );
    }

    #[test]
    fn only_the_two_known_keys_can_be_written_or_removed() {
        assert!(check_verb("sharebhai").is_ok());
        assert!(check_verb("sharebhai-dev").is_ok());
        assert!(check_verb("sharebhai\\..\\txtfile").is_err());
        assert!(check_verb("").is_err());
        assert!(write_menu("Other", &[]).is_err());
        assert!(remove_menu("*").is_err());
        let stray = RegKey {
            path: r"Software\Classes\*\shell\openwith".into(),
            values: vec![],
            dwords: vec![],
        };
        assert!(write_menu(VERB_DEV, &[stray]).is_err());
    }

    #[test]
    fn arrivals_one_by_one_become_one_group_per_target() {
        let mut b = Batcher::default();
        let p = |n: &str| PathBuf::from(n);
        b.push(SendTarget::All, p("a.jpg"), 0);
        b.push(SendTarget::All, p("b.jpg"), 200);
        b.push(SendTarget::Shelf, p("c.jpg"), 300);
        b.push(SendTarget::All, p("c2.jpg"), 400);
        b.push(SendTarget::All, p("b.jpg"), 450); // the same file twice counts once
        // Not yet: everything is within 600 ms of its group's last arrival.
        assert!(b.ready(800).is_empty());
        // The shelf group went quiet first.
        let r = b.ready(900);
        assert_eq!(r, vec![(SendTarget::Shelf, vec![p("c.jpg")])]);
        // All devices went quiet 600 ms after its last file (450).
        assert!(b.ready(1049).is_empty());
        let r = b.ready(1050);
        assert_eq!(
            r,
            vec![(SendTarget::All, vec![p("a.jpg"), p("b.jpg"), p("c2.jpg")])]
        );
        assert!(b.is_empty());
    }

    #[test]
    fn a_long_stream_of_arrivals_is_flushed_anyway() {
        let mut b = Batcher::default();
        for i in 0..100u64 {
            b.push(SendTarget::All, PathBuf::from(format!("f{i}")), i * 100);
        }
        // Still arriving every 100 ms, but nothing waits more than 5 s.
        let r = b.ready(9_900);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].1.len(), 100);
    }
}
