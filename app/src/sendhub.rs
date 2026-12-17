//! Files that arrive by command line (Explorer's "Share with sharebhai" entry)
//! and the right-click entry itself. Explorer starts the command once per
//! selected file, so arrivals are gathered for a moment and offered together.

use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use phone_share::core::{Core, Event, SystemSetting};
use phone_share::menu::{self, Batcher, Cli, SendTarget};
use phone_share::startup;

use crate::island::Island;
use tauri::{AppHandle, Manager};

type Arrival = (SendTarget, PathBuf);

/// Arrivals that came before the app finished starting.
static EARLY: Mutex<Vec<Arrival>> = Mutex::new(Vec::new());

/// The real app uses the key "sharebhai"; a copy run under another identifier
/// (a test build) uses "sharebhai-dev", so it can never overwrite or remove
/// the real one.
pub fn verb_for(identifier: &str) -> &'static str {
    if identifier == "dev.sharebhai.app" {
        menu::VERB
    } else {
        menu::VERB_DEV
    }
}

pub struct Dispatch(mpsc::Sender<Arrival>);

impl Dispatch {
    /// Start the thread that groups arrivals and hands each group to the core.
    pub fn start(core: Arc<Core>) -> Dispatch {
        let (tx, rx) = mpsc::channel::<Arrival>();
        let _ = std::thread::Builder::new()
            .name("send-batch".into())
            .spawn(move || {
                let t0 = Instant::now();
                let now = || t0.elapsed().as_millis() as u64;
                let mut batcher = Batcher::default();
                loop {
                    // Asleep until something arrives; then wake often enough
                    // to notice when the arrivals have gone quiet.
                    let msg = if batcher.is_empty() {
                        match rx.recv() {
                            Ok(m) => Some(m),
                            Err(_) => break,
                        }
                    } else {
                        match rx.recv_timeout(Duration::from_millis(100)) {
                            Ok(m) => Some(m),
                            Err(RecvTimeoutError::Timeout) => None,
                            Err(RecvTimeoutError::Disconnected) => break,
                        }
                    };
                    if let Some((target, path)) = msg {
                        batcher.push(target, path, now());
                    }
                    for (target, paths) in batcher.ready(now()) {
                        let out = core.send_paths(&target, &paths);
                        for id in out.items {
                            core.make_thumb(id);
                        }
                    }
                }
            });
        let d = Dispatch(tx);
        let early = std::mem::take(&mut *EARLY.lock().unwrap_or_else(|e| e.into_inner()));
        for a in early {
            let _ = d.0.send(a);
        }
        d
    }

    pub fn send(&self, a: Arrival) {
        let _ = self.0.send(a);
    }
}

/// An argument list from a second launch (or this one). Returns true when it
/// was a request of ours, so the caller does not also bring the island back.
pub fn handle_args(app: &AppHandle, args: Vec<String>) -> bool {
    match menu::parse_args(args) {
        Ok(Cli::Send { target, path }) => {
            match app.try_state::<Dispatch>() {
                Some(d) => d.send((target, path)),
                None => EARLY
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((target, path)),
            }
            true
        }
        Ok(Cli::Pick(paths)) => {
            if let Some(core) = app.try_state::<Arc<Core>>() {
                core.begin_pick(paths);
            }
            if let Some(i) = app.try_state::<Arc<Island>>() {
                i.set_user_hidden(app, false);
                i.focus(app);
            }
            true
        }
        Ok(Cli::AddPhone) => {
            if let Some(i) = app.try_state::<Arc<Island>>() {
                i.set_user_hidden(app, false);
                i.add_phone(app);
                i.focus(app);
            }
            true
        }
        _ => false,
    }
}

/// Keep Explorer's menu and the start-with-Windows entry in step with the
/// paired devices and the settings.
pub async fn registry_sync(core: Arc<Core>, verb: &'static str) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut rx = core.subscribe();
    let mut applied: Option<(bool, Vec<(String, String)>)> = None;
    let mut applied_startup: Option<bool> = None;
    loop {
        let startup = core.settings().start_with_windows;
        let retry_startup = core.take_system_retry(SystemSetting::StartWithWindows);
        if applied_startup != Some(startup) || retry_startup {
            let exe = exe.clone();
            let done = tokio::task::spawn_blocking(move || {
                startup::set_start_with_windows(verb, &exe, startup)
            })
            .await;
            let result = match done {
                Ok(r) => r,
                Err(e) => Err(format!("the start with Windows task failed: {e}")),
            };
            if let Err(e) = &result {
                tracing::warn!("start with Windows was not updated: {e}");
            }
            core.note_system_setting(SystemSetting::StartWithWindows, startup, result);
            applied_startup = Some(startup);
        }
        let want = (core.settings().explorer_menu, core.devices_list());
        let retry_menu = core.take_system_retry(SystemSetting::ExplorerMenu);
        if applied.as_ref() != Some(&want) || retry_menu {
            let (on, devices) = want.clone();
            let exe = exe.clone();
            let done = tokio::task::spawn_blocking(move || {
                if on {
                    menu::write_menu(verb, &menu::menu_keys(verb, &exe, &devices))
                        .and_then(|()| menu::write_sendto(verb, &exe))
                } else {
                    menu::remove_menu(verb).and_then(|()| menu::remove_sendto(verb))
                }
            })
            .await;
            let result = match done {
                Ok(r) => r,
                Err(e) => Err(format!("the Explorer menu task failed: {e}")),
            };
            if let Err(e) = &result {
                tracing::warn!("the Explorer menu was not updated: {e}");
            }
            core.note_system_setting(SystemSetting::ExplorerMenu, want.0, result);
            applied = Some(want);
        }
        // Wait for a change that can matter, then let a burst of them settle.
        loop {
            match rx.recv().await {
                Ok(Event::Changed | Event::Revoked(_))
                | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => break,
                Ok(_) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        while rx.try_recv().is_ok() {}
    }
}
