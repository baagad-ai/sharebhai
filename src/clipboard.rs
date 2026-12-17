//! Text clipboard access and the Windows change listener.
//!
//! Copies that Windows apps mark as private (password managers do) are never
//! stored or sent: see `PrivacyMarks`.
//!
//! ponytail: text only. Images and file lists are ignored in Phase 1.
//! Upgrade trigger: Phase 2/3 when images and files are handled.

use std::sync::Arc;

use crate::core::Core;

/// The Windows clipboard formats an app sets to say "keep this private".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PrivacyMarks {
    /// ExcludeClipboardContentFromMonitorProcessing is present.
    pub exclude_from_monitoring: bool,
    /// CanIncludeInClipboardHistory, when present (0 means no).
    pub history: Option<u32>,
    /// CanUploadToCloudClipboard, when present (0 means no).
    pub cloud: Option<u32>,
}

impl PrivacyMarks {
    pub fn is_private(&self) -> bool {
        self.exclude_from_monitoring || self.history == Some(0) || self.cloud == Some(0)
    }
}

/// What to do when the clipboard changes. A private copy is neither read, stored
/// nor sent; the page is told so it can say so. Nothing happens when push is
/// off, because then nothing would have been stored anyway.
pub fn on_change(
    core: &Core,
    marks: impl FnOnce() -> PrivacyMarks,
    read: impl FnOnce() -> Option<String>,
) {
    if !core.clipboard_push_on() {
        return;
    }
    if marks().is_private() {
        core.note_private_skip();
        return;
    }
    if let Some(text) = read() {
        core.on_pc_clipboard(text);
    }
}

#[cfg(windows)]
pub fn privacy_marks() -> PrivacyMarks {
    use clipboard_win::{raw, register_format};

    let avail = |name: &str| {
        register_format(name)
            .filter(|f| raw::is_format_avail(f.get()))
            .map(|f| f.get())
    };
    // Reading a value needs the clipboard open. If it will not open, only the
    // marker format (which needs no open) is known.
    let open = clipboard_win::Clipboard::new_attempts(5).ok();
    let dword = |name: &str| {
        let f = avail(name)?;
        open.as_ref()?;
        let mut buf = Vec::new();
        raw::get_vec(f, &mut buf).ok()?;
        buf.get(..4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    PrivacyMarks {
        exclude_from_monitoring: avail("ExcludeClipboardContentFromMonitorProcessing").is_some(),
        history: dword("CanIncludeInClipboardHistory"),
        cloud: dword("CanUploadToCloudClipboard"),
    }
}

#[cfg(not(windows))]
pub fn privacy_marks() -> PrivacyMarks {
    PrivacyMarks::default()
}

pub fn read_text() -> Option<String> {
    for _ in 0..5 {
        if let Ok(mut c) = arboard::Clipboard::new()
            && let Ok(t) = c.get_text()
        {
            return Some(t);
        }
        // Another app may hold the clipboard open for a moment.
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    None
}

pub fn write_text(text: &str) -> Result<(), String> {
    let mut c = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    c.set_text(text.to_string()).map_err(|e| e.to_string())
}

/// Start the clipboard change listener on its own thread. Does nothing off Windows.
#[cfg(windows)]
pub fn start_watcher(core: Arc<Core>) {
    use clipboard_master::{CallbackResult, ClipboardHandler, Master};

    struct Handler(Arc<Core>);

    impl ClipboardHandler for Handler {
        fn on_clipboard_change(&mut self) -> CallbackResult {
            on_change(&self.0, privacy_marks, read_text);
            CallbackResult::Next
        }

        fn on_clipboard_error(&mut self, error: std::io::Error) -> CallbackResult {
            tracing::warn!("clipboard listener error: {error}");
            CallbackResult::Next
        }
    }

    let spawned = std::thread::Builder::new()
        .name("clipboard-watcher".into())
        .spawn(move || match Master::new(Handler(core)) {
            Ok(mut m) => {
                if let Err(e) = m.run() {
                    tracing::warn!("clipboard listener stopped: {e}");
                }
            }
            Err(e) => tracing::warn!("clipboard listener could not start: {e}"),
        });
    if let Err(e) = spawned {
        tracing::warn!("clipboard listener thread failed: {e}");
    }
}

#[cfg(not(windows))]
pub fn start_watcher(_core: Arc<Core>) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Config, SettingsUpdate};

    fn core(push: bool) -> Core {
        let c = Core::new(
            Config {
                clipboard: false,
                ..Config::default()
            },
            8787,
            None,
        );
        c.update_settings(SettingsUpdate {
            pc_clipboard_push: Some(push),
            ..SettingsUpdate::default()
        });
        let token = c.pair_url().split("#t=").nth(1).unwrap().to_string();
        let (id, _) = c.pair(&token, "phone").unwrap();
        c.approve(&id).unwrap();
        c
    }

    #[test]
    fn with_no_phone_paired_the_clipboard_is_not_read() {
        let c = Core::new(
            Config {
                clipboard: false,
                ..Config::default()
            },
            8787,
            None,
        );
        on_change(&c, PrivacyMarks::default, || {
            panic!("no phone can receive it")
        });
        assert!(c.history().is_empty());
    }

    #[test]
    fn with_push_off_or_no_phone_the_privacy_marks_are_not_read() {
        let off = core(false);
        on_change(&off, || panic!("push is off"), || panic!("push is off"));
        let none = Core::new(
            Config {
                clipboard: false,
                ..Config::default()
            },
            8787,
            None,
        );
        on_change(&none, || panic!("no phone"), || panic!("no phone"));
    }

    #[test]
    fn any_private_mark_makes_a_copy_private() {
        assert!(!PrivacyMarks::default().is_private());
        let on = |m: PrivacyMarks| m.is_private();
        assert!(on(PrivacyMarks {
            exclude_from_monitoring: true,
            ..Default::default()
        }));
        assert!(on(PrivacyMarks {
            history: Some(0),
            ..Default::default()
        }));
        assert!(on(PrivacyMarks {
            cloud: Some(0),
            ..Default::default()
        }));
        // A 1 means "allowed", not private.
        assert!(!on(PrivacyMarks {
            history: Some(1),
            cloud: Some(1),
            ..Default::default()
        }));
    }

    #[test]
    fn a_private_copy_is_not_read_stored_or_sent() {
        let c = core(true);
        let private = PrivacyMarks {
            history: Some(0),
            ..Default::default()
        };
        on_change(
            &c,
            move || private,
            || panic!("must not read a private copy"),
        );
        assert!(c.history().is_empty());
        assert!(c.snapshot()["privateSkippedAt"].as_u64().unwrap() > 0);
    }

    #[test]
    fn a_normal_copy_is_stored_and_nothing_happens_when_push_is_off() {
        let c = core(true);
        on_change(&c, PrivacyMarks::default, || Some("hello".into()));
        assert_eq!(c.history().len(), 1);
        assert_eq!(c.snapshot()["privateSkippedAt"].as_u64().unwrap(), 0);

        let off = core(false);
        let private = PrivacyMarks {
            exclude_from_monitoring: true,
            ..Default::default()
        };
        on_change(&off, move || private, || panic!("push is off"));
        assert_eq!(off.snapshot()["privateSkippedAt"].as_u64().unwrap(), 0);
    }
}
