//! Start with Windows: one value under the current user's Run key, so no
//! admin rights are needed. The value name is the same as the Explorer
//! menu's key, so a test copy can never overwrite or remove the real one.

use std::path::Path;

use crate::menu::ALLOWED_VERBS;
use crate::store::Store;

pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The command Windows runs at sign-in.
pub fn run_command(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Add or remove this copy's Run value. `name` is the menu verb for this build.
pub fn set_start_with_windows(name: &str, exe: &Path, on: bool) -> Result<(), String> {
    if !ALLOWED_VERBS.contains(&name) {
        return Err(format!("refusing to touch the Run value \"{name}\""));
    }
    #[cfg(windows)]
    {
        use crate::menu::win;
        if on {
            win::write_key(RUN_KEY, &[(name.to_string(), run_command(exe))])
        } else {
            win::delete_value(RUN_KEY, name)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (exe, on);
        Ok(())
    }
}

pub const INSTALL_KEY: &str = r"Software\sharebhai\Install";
pub const INSTALL_VALUE: &str = "StartWithWindows";
const SETTING: &str = "start_with_windows";

/// The installer's one-time request, if it left one.
pub fn install_choice() -> Option<bool> {
    #[cfg(windows)]
    {
        crate::menu::win::read_dword(INSTALL_KEY, INSTALL_VALUE).map(|v| v != 0)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Carry the installer's checkbox into the saved setting. Returns true once
/// it is saved, so the request can be removed and the setting alone decides.
pub fn apply_install_choice(store: &Store, choice: Option<bool>) -> bool {
    let Some(on) = choice else {
        return false;
    };
    match store.set_setting(SETTING, if on { "1" } else { "0" }) {
        Ok(()) => true,
        Err(e) => {
            tracing::warn!("the installer's start with Windows choice was not saved: {e}");
            false
        }
    }
}

/// Apply and clear the installer's request. Run once, on the installed copy.
pub fn consume_install_choice(store: &Store) {
    if apply_install_choice(store, install_choice()) {
        #[cfg(windows)]
        if let Err(e) = crate::menu::win::delete_value(INSTALL_KEY, INSTALL_VALUE) {
            tracing::warn!("{e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn an_unticked_installer_box_becomes_the_setting() {
        let store = Store::memory();
        assert!(apply_install_choice(&store, Some(false)));
        assert_eq!(store.setting(SETTING).as_deref(), Some("0"));
    }

    #[test]
    fn a_reinstall_choice_replaces_an_older_saved_setting() {
        let store = Store::memory();
        store.set_setting(SETTING, "0").unwrap();
        assert!(apply_install_choice(&store, Some(true)));
        assert_eq!(store.setting(SETTING).as_deref(), Some("1"));
    }

    #[test]
    fn no_installer_request_leaves_the_setting_alone() {
        let store = Store::memory();
        assert!(!apply_install_choice(&store, None));
        assert_eq!(store.setting(SETTING), None);
    }

    #[test]
    fn the_command_quotes_a_path_with_spaces() {
        let exe = PathBuf::from(r"C:\Users\A B\AppData\Local\sharebhai\sharebhai.exe");
        assert_eq!(
            run_command(&exe),
            r#""C:\Users\A B\AppData\Local\sharebhai\sharebhai.exe""#
        );
    }

    #[test]
    fn only_the_two_known_names_can_be_written_or_removed() {
        let exe = PathBuf::from(r"C:\x\sharebhai.exe");
        assert!(set_start_with_windows("Explorer", &exe, true).is_err());
        assert!(set_start_with_windows("OneDrive", &exe, false).is_err());
    }
}
