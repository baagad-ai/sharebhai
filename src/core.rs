//! Shared server state: pairing, sessions, the feed and settings.
//!
//! Pairing requests are in memory. Paired devices, history and settings are
//! saved in the store (src/store.rs). Nothing here touches the network or the
//! clipboard, so the rules can be unit tested without either.

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, watch};

use crate::store::{Counts, Query, SavedDevice, Store, clean_board};

mod send;
mod transfer;
use crate::tls::Tls;
pub use send::{SendOutcome, notice_text};
use transfer::{Active, Ticket};
pub use transfer::{Download, Targets, TransferView, Upload};

/// How many of the newest items the snapshot and a phone's history carry (pins come on top).
pub const MAX_FEED: usize = 200;
pub const DEFAULT_RETENTION_DAYS: u32 = 30;
pub const DEFAULT_RETENTION_COUNT: u32 = 2000;
pub const DEFAULT_MAX_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MIN_FILE_BYTES: u64 = 1024 * 1024;
const MAX_FILE_BYTES: u64 = 1024 * 1024 * 1024 * 1024;
pub const MAX_TEXT_BYTES: usize = 1024 * 1024;
pub const MAX_PENDING: usize = 3;
const DEFAULT_ROTATING_LINE: RotatingLine = RotatingLine {
    last_item: true,
    phones_here: true,
    tips: true,
    today: false,
};
pub const PAIRING_TTL: Duration = Duration::from_secs(2 * 60);
const REQUEST_TTL_MS: u64 = 10 * 60 * 1000;
const REQUEST_KEEP_MS: u64 = 60 * 60 * 1000;
const DEDUPE_WINDOW_MS: u64 = 500;
const ECHO_WINDOW_MS: u64 = 3000;
pub const HANDOFF_TTL_MS: u64 = 60 * 1000;
const MAX_HANDOFFS: usize = 20;
const MIN_DAYS: u32 = 1;
const MAX_DAYS: u32 = 3650;
const MIN_COUNT: u32 = 10;
const MAX_COUNT: u32 = 100_000;

pub fn local_midnight_ms(now: u64, utc_offset_minutes: i32) -> u64 {
    let offset = i64::from(utc_offset_minutes) * 60_000;
    let local = now as i64 + offset;
    (local - local.rem_euclid(86_400_000) - offset).max(0) as u64
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

const MAX_NAME_CHARS: usize = 64;

fn token_key(session_token: &str) -> String {
    use sha2::{Digest, Sha256};
    URL_SAFE_NO_PAD.encode(Sha256::digest(session_token.as_bytes()))
}

fn random_b64(bytes: usize) -> String {
    let mut buf = [0u8; 32];
    rand::fill(&mut buf[..bytes]);
    URL_SAFE_NO_PAD.encode(&buf[..bytes])
}

/// 32 random bytes, base64url without padding (43 characters).
pub fn new_session_token() -> String {
    random_b64(32)
}

fn new_code() -> String {
    format!("{:04}", rand::random_range(0..10_000u32))
}

#[derive(Debug, PartialEq, Eq)]
pub enum CoreError {
    BadToken(&'static str),
    TooManyPending,
    Empty,
    TooLarge,
    NotFound,
    Conflict(&'static str),
    /// A device name with nothing left once it is cleaned.
    BadName,
    /// The history file could not be written.
    Storage,
    /// The file is over the size limit.
    FileTooLarge,
    /// There is not enough free disk space for the file.
    NoSpace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Direction {
    #[serde(rename = "phone->pc")]
    PhoneToPc,
    #[serde(rename = "pc->phone")]
    PcToPhone,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: u64,
    pub direction: Direction,
    pub kind: &'static str,
    pub text: String,
    pub created_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_device: Option<String>,
    pub pinned: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub board: Option<String>,
    /// For a file: the paired device it came from or is for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<FileInfo>,
}

/// What the page may know about a saved file. The path on disk is never sent.
/// What a phone has done with a clip the PC sent. A state only moves forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipState {
    Waiting,
    Synced,
    Copied,
}

/// How many recent PC clips keep a state per phone.
pub const MAX_CLIP_STATES: usize = 50;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub name: String,
    pub size: u64,
    pub mime: String,
    /// receiving, sending, offered or done.
    pub state: String,
    pub thumb: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BhaiEnergy {
    Lively,
    Calm,
    Still,
}

impl BhaiEnergy {
    fn as_str(self) -> &'static str {
        match self {
            BhaiEnergy::Lively => "lively",
            BhaiEnergy::Calm => "calm",
            BhaiEnergy::Still => "still",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "lively" => Some(BhaiEnergy::Lively),
            "calm" => Some(BhaiEnergy::Calm),
            "still" => Some(BhaiEnergy::Still),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RotatingLine {
    pub last_item: bool,
    pub phones_here: bool,
    pub tips: bool,
    pub today: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RotatingLineUpdate {
    pub last_item: Option<bool>,
    pub phones_here: Option<bool>,
    pub tips: Option<bool>,
    pub today: Option<bool>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub pc_clipboard_push: bool,
    pub phone_clipboard_to_pc: bool,
    /// Unpinned items older than this many days are deleted.
    pub retention_days: u32,
    /// At most this many unpinned items are kept.
    pub retention_count: u32,
    /// Largest file a phone may send, in bytes.
    pub max_file_bytes: u64,
    /// Show "Share with sharebhai" in Explorer's right-click menu.
    pub explorer_menu: bool,
    /// Start sharebhai when this Windows user signs in.
    pub start_with_windows: bool,
    /// The first-run setup was finished or skipped.
    pub setup_done: bool,
    /// The person chose to open the LAN listener (after the firewall explanation).
    /// Until then the server answers on this PC only, so Windows cannot ask early.
    pub lan_enabled: bool,
    pub show_bhai: bool,
    pub bhai_energy: BhaiEnergy,
    pub rotating_line: RotatingLine,
    pub last_wink_at: u64,
    pub last_tip_at: u64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsUpdate {
    pub pc_clipboard_push: Option<bool>,
    pub phone_clipboard_to_pc: Option<bool>,
    pub retention_days: Option<u32>,
    pub retention_count: Option<u32>,
    pub max_file_bytes: Option<u64>,
    pub explorer_menu: Option<bool>,
    pub start_with_windows: Option<bool>,
    pub setup_done: Option<bool>,
    /// Where received files go. Applied through `Core::set_receive_dir`.
    pub receive_dir: Option<String>,
    pub show_bhai: Option<bool>,
    pub bhai_energy: Option<BhaiEnergy>,
    pub rotating_line: Option<RotatingLineUpdate>,
    pub last_wink_at: Option<u64>,
    pub last_tip_at: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub connected_at: u64,
    pub name_auto: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingView {
    pub id: String,
    pub device_name: String,
    pub code: String,
    pub created_at: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PollState {
    Pending,
    Approved,
    Denied,
    Expired,
}

impl PollState {
    pub fn as_str(&self) -> &'static str {
        match self {
            PollState::Pending => "pending",
            PollState::Approved => "approved",
            PollState::Denied => "denied",
            PollState::Expired => "expired",
        }
    }
}

#[derive(Debug)]
pub struct PollResult {
    pub state: PollState,
    /// Present exactly once, on the first poll after approval.
    pub session_token: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemSetting {
    StartWithWindows,
    ExplorerMenu,
}

impl SystemSetting {
    fn json_key(self) -> &'static str {
        match self {
            SystemSetting::StartWithWindows => "startWithWindows",
            SystemSetting::ExplorerMenu => "explorerMenu",
        }
    }

    fn refusal(self, wanted: bool) -> String {
        match self {
            SystemSetting::StartWithWindows => format!(
                "Windows did not accept the change. Try again, or turn it {} in Settings \u{203a} Apps \u{203a} Startup.",
                if wanted { "on" } else { "off" }
            ),
            SystemSetting::ExplorerMenu => {
                "Windows did not accept the change. Try again, or restart sharebhai.".to_string()
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct SendResult {
    id: u64,
    failed: bool,
    text: String,
    item: Option<u64>,
}

struct Batch {
    pending: Vec<u64>,
    label: String,
}

const MAX_BATCHES: usize = 50;

/// What subscribers (phone sockets, the PC socket) are told about.
#[derive(Clone, Debug)]
pub enum Event {
    /// Something the PC page shows has changed; send a fresh snapshot.
    Changed,
    /// A feed item to push to every phone.
    Item(Item),
    /// A device was revoked; its socket must close.
    Revoked(String),
    /// A device's name changed: its id and the new name.
    Renamed(String, String),
    /// A file transfer moved on (bytes, state). Not a full snapshot.
    Progress(TransferView),
    /// The PC asks this device to open its secure steps.
    Secure(String),
}

#[derive(Clone, Debug)]
pub struct Config {
    pub pairing_ttl: Duration,
    /// Allow reading and writing the real Windows clipboard.
    pub clipboard: bool,
    /// Where received files go. None means Downloads\sharebhai.
    pub receive_dir: Option<PathBuf>,
    /// Where to keep saved history. None means the default: sharebhai's data folder.
    pub store_path: Option<std::path::PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            pairing_ttl: PAIRING_TTL,
            clipboard: true,
            receive_dir: None,
            store_path: None,
        }
    }
}

#[derive(PartialEq, Eq)]
enum ReqState {
    Pending,
    Approved,
    Denied,
}

struct Request {
    device_name: String,
    code: String,
    created_at: u64,
    state: ReqState,
    session_token: Option<String>,
    delivered: bool,
}

struct Pairing {
    token: String,
    expires_at: u64,
}

struct Handoff {
    session_token: String,
    expires_at: u64,
}

struct Inner {
    pairing: Pairing,
    handoffs: HashMap<String, Handoff>,
    /// Origin of each device's latest connection, by device id.
    last_origin: HashMap<String, String>,
    requests: HashMap<String, Request>,
    /// Paired devices, keyed by a hash of their session token.
    sessions: HashMap<String, Device>,
    /// Bumped on every change to saved history; the page refetches searches on it.
    rev: u64,
    /// The last short line for the island to show: a number that rises, and the text.
    notice: (u64, String),
    /// The LAN listener: open, really bound (false when the run is loopback only), and why not.
    lan: (bool, bool, Option<String>),
    /// The LAN stayed closed only because this network is Public.
    public_blocked: bool,
    public_ok: Vec<String>,
    public_now: bool,
    receive_dir: PathBuf,
    /// When a private clipboard copy was last skipped (ms), 0 for never.
    private_skip_at: u64,
    settings: Settings,
    setting_errors: HashMap<SystemSetting, String>,
    setting_retries: Vec<SystemSetting>,
    send_result: SendResult,
    batches: Vec<Batch>,
    last_phone_text: Option<(String, u64)>,
    last_pushed: Option<(String, u64)>,
    /// Recent PC clips, by item id: each paired phone's state.
    clips: std::collections::BTreeMap<u64, HashMap<String, ClipState>>,
}

#[derive(Clone)]
pub struct LanConn(watch::Receiver<u64>);

impl LanConn {
    pub async fn closed(&mut self) {
        let _ = self.0.changed().await;
    }
}

pub struct Core {
    inner: Mutex<Inner>,
    tx: broadcast::Sender<Event>,
    cfg: Config,
    port: u16,
    lan_ip: Option<Ipv4Addr>,
    https: Option<(Arc<Tls>, u16)>,
    /// Why HTTPS is not running, when it should have been.
    https_error: Option<String>,
    store: Store,
    /// Why the history file could not be opened (history is then in memory only).
    store_error: Option<String>,
    /// Where thumbnails are cached.
    data_dir: PathBuf,
    transfers: Mutex<HashMap<u64, Active>>,
    tickets: Mutex<HashMap<String, Ticket>>,
    /// Paired devices with an open socket, and how many sockets each has.
    connected: Mutex<HashMap<String, usize>>,
    /// Where the Island window says its visible shape is (for click-through).
    island: Mutex<crate::island::Shape>,
    /// Files chosen in Explorer's Send to, waiting for a target.
    pick: Mutex<send::Pick>,
    lan_tasks: Mutex<Vec<tokio::task::AbortHandle>>,
    lan_stop: watch::Sender<u64>,
    lan_gate: tokio::sync::Mutex<()>,
}

fn unique_name(sessions: &HashMap<String, Device>, wanted: &str, own_id: Option<&str>) -> String {
    let taken = |name: &str| {
        sessions
            .values()
            .any(|d| Some(d.id.as_str()) != own_id && d.name.to_lowercase() == name.to_lowercase())
    };
    if !taken(wanted) {
        return wanted.to_string();
    }
    (2u32..)
        .map(|n| {
            let suffix = format!(" {n}");
            let room = MAX_NAME_CHARS - suffix.chars().count();
            let base: String = wanted.chars().take(room).collect();
            format!("{}{suffix}", base.trim_end())
        })
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| wanted.to_string())
}

fn tidy_name(raw: &str) -> String {
    let s: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    s.trim().to_string()
}

fn clean_name(raw: &str) -> String {
    let s = tidy_name(raw);
    if s.is_empty() { "Phone".to_string() } else { s }
}

impl Core {
    pub fn new(cfg: Config, port: u16, lan_ip: Option<Ipv4Addr>) -> Self {
        let (tx, _) = broadcast::channel(256);
        let pairing = Pairing {
            token: random_b64(16),
            expires_at: now_ms() + cfg.pairing_ttl.as_millis() as u64,
        };
        Core {
            inner: Mutex::new(Inner {
                pairing,
                handoffs: HashMap::new(),
                last_origin: HashMap::new(),
                requests: HashMap::new(),
                sessions: HashMap::new(),
                rev: 0,
                notice: (0, String::new()),
                lan: (false, false, None),
                public_blocked: false,
                public_ok: Vec::new(),
                public_now: false,
                receive_dir: cfg
                    .receive_dir
                    .clone()
                    .or_else(|| dirs::download_dir().map(|d| d.join("sharebhai")))
                    .unwrap_or_else(|| std::env::temp_dir().join("sharebhai-received")),
                private_skip_at: 0,
                setting_errors: HashMap::new(),
                setting_retries: Vec::new(),
                send_result: SendResult::default(),
                batches: Vec::new(),
                settings: Settings {
                    pc_clipboard_push: true,
                    phone_clipboard_to_pc: true,
                    retention_days: DEFAULT_RETENTION_DAYS,
                    retention_count: DEFAULT_RETENTION_COUNT,
                    max_file_bytes: DEFAULT_MAX_FILE_BYTES,
                    explorer_menu: true,
                    start_with_windows: true,
                    setup_done: false,
                    lan_enabled: false,
                    show_bhai: true,
                    bhai_energy: BhaiEnergy::Calm,
                    rotating_line: DEFAULT_ROTATING_LINE,
                    last_wink_at: 0,
                    last_tip_at: 0,
                },
                last_phone_text: None,
                last_pushed: None,
                clips: std::collections::BTreeMap::new(),
            }),
            tx,
            cfg,
            port,
            lan_ip,
            https: None,
            https_error: None,
            store: Store::memory(),
            store_error: None,
            data_dir: std::env::temp_dir().join("sharebhai-data"),
            transfers: Mutex::new(HashMap::new()),
            tickets: Mutex::new(HashMap::new()),
            connected: Mutex::new(HashMap::new()),
            island: Mutex::new(crate::island::Shape::default()),
            pick: Mutex::new(send::Pick::default()),
            lan_tasks: Mutex::new(Vec::new()),
            lan_stop: watch::channel(0).0,
            lan_gate: tokio::sync::Mutex::new(()),
        }
    }

    /// Attach the HTTPS side. Call before sharing the core.
    pub fn with_https(mut self, tls: Arc<Tls>, https_port: u16) -> Self {
        self.https = Some((tls, https_port));
        self
    }

    /// Record why HTTPS could not start; it shows as a warning on the PC page.
    pub fn with_https_error(mut self, why: String) -> Self {
        self.https_error = Some(why);
        self
    }

    /// Use a saved history. Loads the saved settings and applies retention once.
    pub fn with_store(mut self, store: Store) -> Self {
        self.store = store;
        let load = |key: &str| self.store.setting(key);
        let flag = |key: &str, default: bool| load(key).map_or(default, |v| v == "1");
        let num = |key: &str, default: u32, lo: u32, hi: u32| {
            load(key)
                .and_then(|v| v.parse::<u32>().ok())
                .map_or(default, |v| v.clamp(lo, hi))
        };
        let settings = Settings {
            pc_clipboard_push: flag("pc_clipboard_push", true),
            phone_clipboard_to_pc: flag("phone_clipboard_to_pc", true),
            retention_days: num("retention_days", DEFAULT_RETENTION_DAYS, MIN_DAYS, MAX_DAYS),
            retention_count: num(
                "retention_count",
                DEFAULT_RETENTION_COUNT,
                MIN_COUNT,
                MAX_COUNT,
            ),
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            explorer_menu: flag("explorer_menu", true),
            start_with_windows: flag("start_with_windows", true),
            setup_done: flag("setup_done", false),
            lan_enabled: flag("lan_enabled", false),
            show_bhai: flag("show_bhai", true),
            bhai_energy: load("bhai_energy")
                .and_then(|v| BhaiEnergy::parse(&v))
                .unwrap_or(BhaiEnergy::Calm),
            rotating_line: RotatingLine {
                last_item: flag("rotating_last_item", DEFAULT_ROTATING_LINE.last_item),
                phones_here: flag("rotating_phones_here", DEFAULT_ROTATING_LINE.phones_here),
                tips: flag("rotating_tips", DEFAULT_ROTATING_LINE.tips),
                today: flag("rotating_today", DEFAULT_ROTATING_LINE.today),
            },
            last_wink_at: load("last_wink_at")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            last_tip_at: load("last_tip_at")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
        };
        let public_ok: Vec<String> = match self.store.try_setting("public_ok") {
            Ok(v) => v
                .map(|v| {
                    v.lines()
                        .filter(|l| !l.is_empty())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            Err(e) => {
                tracing::warn!(
                    "could not read the Public network choices, sharing on Public networks will ask again: {e}"
                );
                Vec::new()
            }
        };
        self.lock().public_ok = public_ok;
        let max_file_bytes = load("max_file_bytes")
            .and_then(|v| v.parse::<u64>().ok())
            .map_or(DEFAULT_MAX_FILE_BYTES, |v| {
                v.clamp(MIN_FILE_BYTES, MAX_FILE_BYTES)
            });
        let saved_dir = load("receive_dir")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute());
        {
            let mut g = self.lock();
            g.settings = Settings {
                max_file_bytes,
                ..settings
            };
            if let Some(dir) = saved_dir {
                g.receive_dir = dir;
            }
        }
        match self.store.devices() {
            Ok(saved) => {
                let mut g = self.lock();
                for d in saved {
                    if !d.last_origin.is_empty() {
                        g.last_origin.insert(d.id.clone(), d.last_origin);
                    }
                    g.sessions.insert(
                        d.token_hash,
                        Device {
                            id: d.id,
                            name: d.name,
                            connected_at: d.paired_at,
                            name_auto: d.name_auto,
                        },
                    );
                }
            }
            Err(e) => tracing::error!("could not load paired devices: {e}"),
        }
        if let Some(dir) = self.store.dir() {
            self.data_dir = dir.to_path_buf();
        }
        // A transfer cannot survive a restart: drop half-received files.
        if let Ok(parts) = self.store.recover_transfers() {
            for part in parts {
                let _ = std::fs::remove_file(part);
            }
        }
        self.prune();
        self
    }

    /// Record why the history file could not be used; it shows as a warning.
    pub fn with_store_error(mut self, why: String) -> Self {
        self.store_error = Some(why);
        self
    }

    /// This PC's LAN address, if it has one.
    pub fn lan_ip(&self) -> Option<Ipv4Addr> {
        self.lan_ip
    }

    /// Record the state of the LAN listener.
    pub fn set_lan(&self, open: bool, bound: bool, error: Option<String>) {
        {
            let mut g = self.lock();
            g.lan = (open, bound, error);
            g.public_blocked = false;
        }
        self.emit(Event::Changed);
    }

    pub fn refuse_public(&self, why: String) {
        {
            let mut g = self.lock();
            g.lan = (false, false, Some(why));
            g.public_blocked = true;
        }
        self.emit(Event::Changed);
    }

    pub fn lan_open(&self) -> bool {
        self.lock().lan.0
    }

    pub fn public_remembered(&self, id: &str) -> bool {
        self.lock().public_ok.iter().any(|n| n == id)
    }

    pub fn remember_public(&self, id: &str) {
        let joined = {
            let mut g = self.lock();
            if !g.public_ok.iter().any(|n| n == id) {
                g.public_ok.push(id.to_string());
            }
            g.public_ok.join("\n")
        };
        if let Err(e) = self.store.set_setting("public_ok", &joined) {
            tracing::warn!("could not save the Public network choice: {e}");
        }
    }

    pub fn set_public_in_use(&self, on: bool) {
        let changed = std::mem::replace(&mut self.lock().public_now, on) != on;
        if changed {
            self.emit(Event::Changed);
        }
    }

    pub fn track_lan(&self, task: tokio::task::AbortHandle) {
        self.lan_tasks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(task);
    }

    pub fn lan_bound(&self) -> bool {
        self.lock().lan.1
    }

    pub fn lan_gate(&self) -> &tokio::sync::Mutex<()> {
        &self.lan_gate
    }

    pub fn lan_conn(&self) -> LanConn {
        LanConn(self.lan_stop.subscribe())
    }

    pub fn close_lan(&self, error: Option<String>) {
        for t in self
            .lan_tasks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain(..)
        {
            t.abort();
        }
        self.lan_stop.send_modify(|g| *g += 1);
        self.lock().public_now = false;
        self.set_lan(false, false, error);
    }

    pub fn forget_public_networks(&self) -> Result<(), &'static str> {
        self.store.set_setting("public_ok", "").map_err(|e| {
            tracing::warn!("could not save the Public network choice: {e}");
            "Could not save the change, so nothing changed. Try again."
        })?;
        self.lock().public_ok.clear();
        self.close_lan(None);
        Ok(())
    }

    /// The person chose to open the LAN listener. Saved, so later runs open it at once.
    pub fn remember_lan_enabled(&self) {
        self.update_settings_flag("lan_enabled");
    }

    fn update_settings_flag(&self, key: &str) {
        if key == "lan_enabled" {
            self.lock().settings.lan_enabled = true;
        }
        let _ = self.store.set_setting(key, "1");
        self.emit(Event::Changed);
    }

    pub fn tls(&self) -> Option<&Arc<Tls>> {
        self.https.as_ref().map(|(t, _)| t)
    }

    pub fn https_port(&self) -> Option<u16> {
        self.https.as_ref().map(|(_, p)| *p)
    }

    fn host(&self) -> Ipv4Addr {
        self.lan_ip.unwrap_or(Ipv4Addr::LOCALHOST)
    }

    pub fn https_url(&self) -> Option<String> {
        self.https_port()
            .map(|p| format!("https://{}:{p}/", self.host()))
    }

    /// Every origin this server answers on, for the Origin check on its own POSTs.
    pub fn own_origins(&self) -> Vec<String> {
        let mut hosts = vec![
            "127.0.0.1".to_string(),
            "localhost".to_string(),
            self.host().to_string(),
        ];
        hosts.dedup();
        let mut out = Vec::new();
        for h in &hosts {
            out.push(format!("http://{h}:{}", self.port));
            if let Some(p) = self.https_port() {
                out.push(format!("https://{h}:{p}"));
            }
        }
        out
    }

    /// Absolute HTTP address of a path on this PC (works before the CA is trusted).
    pub fn http_url(&self, path: &str) -> String {
        format!("http://{}:{}{path}", self.host(), self.port)
    }

    // ---- secure handoff ----

    /// Trade a phone's session token for a one-time code that the https page
    /// can claim. The phone keeps its token; the code is only for crossing
    /// from the http origin to the https origin.
    pub fn create_handoff(&self, session_token: &str) -> Result<String, CoreError> {
        self.create_handoff_at(session_token, now_ms())
    }

    pub fn create_handoff_at(&self, session_token: &str, now: u64) -> Result<String, CoreError> {
        if self.https.is_none() {
            return Err(CoreError::Conflict(
                "The secure address is not running. On the PC, quit sharebhai from the tray and open it again.",
            ));
        }
        let mut g = self.lock();
        if !g.sessions.contains_key(&token_key(session_token)) {
            return Err(CoreError::BadToken(
                "This device is not connected. Scan the code on your PC to pair it again.",
            ));
        }
        g.handoffs.retain(|_, h| now < h.expires_at);
        if g.handoffs.len() >= MAX_HANDOFFS {
            return Err(CoreError::TooManyPending);
        }
        let code = random_b64(24);
        g.handoffs.insert(
            code.clone(),
            Handoff {
                session_token: session_token.to_string(),
                expires_at: now + HANDOFF_TTL_MS,
            },
        );
        Ok(code)
    }

    /// Redeem a handoff code for the same device's session token. Single use.
    pub fn claim_handoff(&self, code: &str) -> Result<(String, Device), CoreError> {
        self.claim_handoff_at(code, now_ms())
    }

    pub fn claim_handoff_at(&self, code: &str, now: u64) -> Result<(String, Device), CoreError> {
        let mut g = self.lock();
        g.handoffs.retain(|_, h| now < h.expires_at + 60_000);
        let Some(h) = g.handoffs.remove(code) else {
            return Err(CoreError::BadToken("Unknown or already used code"));
        };
        if now >= h.expires_at {
            return Err(CoreError::BadToken("This code has expired"));
        }
        let Some(device) = g.sessions.get(&token_key(&h.session_token)).cloned() else {
            return Err(CoreError::BadToken("This device is no longer connected"));
        };
        Ok((h.session_token, device))
    }

    /// Remember which origin a device just connected from.
    pub fn note_origin(&self, device_id: &str, origin: Option<&str>) {
        let origin = origin.unwrap_or("").chars().take(100).collect::<String>();
        let changed = {
            let mut g = self.lock();
            if !g.sessions.values().any(|d| d.id == device_id) {
                return;
            }
            g.last_origin.insert(device_id.to_string(), origin.clone()) != Some(origin.clone())
        };
        if let Err(e) = self.store.set_device_origin(device_id, &origin, now_ms()) {
            tracing::warn!("could not save where a device connected from: {e}");
        }
        if changed {
            self.emit(Event::Changed);
        }
    }

    /// After a new CA, no device trusts us yet.
    pub fn clear_secure_flags(&self) {
        self.lock().last_origin.clear();
        if let Err(e) = self.store.clear_device_origins() {
            tracing::warn!("could not clear saved secure flags: {e}");
        }
        self.emit(Event::Changed);
    }

    /// Per device: whether its last connection came from the https origin.
    pub fn devices_secure(&self) -> Vec<serde_json::Value> {
        let g = self.lock();
        let mut devs: Vec<&Device> = g.sessions.values().collect();
        devs.sort_by_key(|d| d.connected_at);
        devs.iter()
            .map(|d| {
                let o = g.last_origin.get(&d.id).map(String::as_str).unwrap_or("");
                serde_json::json!({
                    "deviceId": d.id,
                    "secure": o.starts_with("https://"),
                    "lastSeenOrigin": o,
                })
            })
            .collect()
    }

    /// Fingerprints and addresses for the phone and PC secure screens.
    pub fn secure_info(&self) -> Option<serde_json::Value> {
        let (tls, _) = self.https.as_ref()?;
        let ca = tls.authority();
        Some(serde_json::json!({
            "fingerprintShort": ca.fingerprint_short(),
            "fingerprintSha256": ca.fingerprint_sha256(),
            "httpsUrl": self.https_url(),
            "hasAddress": self.lan_ip.is_some(),
            "caDownloadUrl": self.http_url("/secure/ca.crt"),
            "profileUrl": self.http_url("/secure/sharebhai.mobileconfig"),
        }))
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn emit(&self, ev: Event) {
        // No subscribers is fine.
        let _ = self.tx.send(ev);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn clipboard_enabled(&self) -> bool {
        self.cfg.clipboard
    }

    // ---- pairing ----

    pub fn refresh_pairing(&self) {
        {
            let mut g = self.lock();
            g.pairing = Pairing {
                token: random_b64(16),
                expires_at: now_ms() + self.cfg.pairing_ttl.as_millis() as u64,
            };
        }
        self.emit(Event::Changed);
    }

    /// Validate the one-time token and create a pending request.
    /// A used token is replaced at once, so a reused token is refused.
    pub fn pair(&self, token: &str, device_name: &str) -> Result<(String, String), CoreError> {
        let now = now_ms();
        let out = {
            let mut g = self.lock();
            g.requests
                .retain(|_, r| now < r.created_at + REQUEST_KEEP_MS);
            if g.pairing.token != token {
                return Err(CoreError::BadToken("Unknown or already used code"));
            }
            if now >= g.pairing.expires_at {
                return Err(CoreError::BadToken("This code has expired"));
            }
            let pending = g
                .requests
                .values()
                .filter(|r| r.state == ReqState::Pending && now < r.created_at + REQUEST_TTL_MS)
                .count();
            if pending >= MAX_PENDING {
                return Err(CoreError::TooManyPending);
            }
            let id = random_b64(16);
            let code = new_code();
            g.requests.insert(
                id.clone(),
                Request {
                    device_name: clean_name(device_name),
                    code: code.clone(),
                    created_at: now,
                    state: ReqState::Pending,
                    session_token: None,
                    delivered: false,
                },
            );
            g.pairing = Pairing {
                token: random_b64(16),
                expires_at: now + self.cfg.pairing_ttl.as_millis() as u64,
            };
            (id, code)
        };
        self.emit(Event::Changed);
        Ok(out)
    }

    pub fn poll(&self, id: &str) -> Result<PollResult, CoreError> {
        let now = now_ms();
        let mut g = self.lock();
        let r = g.requests.get_mut(id).ok_or(CoreError::NotFound)?;
        let (state, session_token) = match r.state {
            ReqState::Denied => (PollState::Denied, None),
            ReqState::Pending if now >= r.created_at + REQUEST_TTL_MS => (PollState::Expired, None),
            ReqState::Pending => (PollState::Pending, None),
            ReqState::Approved => {
                let tok = if r.delivered {
                    None
                } else {
                    r.delivered = true;
                    r.session_token.take()
                };
                (PollState::Approved, tok)
            }
        };
        Ok(PollResult {
            state,
            session_token,
        })
    }

    pub fn approve(&self, id: &str) -> Result<Device, CoreError> {
        let now = now_ms();
        let (dev, token_hash) = {
            let mut g = self.lock();
            let r = g.requests.get_mut(id).ok_or(CoreError::NotFound)?;
            if r.state != ReqState::Pending || now >= r.created_at + REQUEST_TTL_MS {
                return Err(CoreError::Conflict("That request was already answered."));
            }
            let wanted = r.device_name.clone();
            let token = new_session_token();
            r.state = ReqState::Approved;
            r.session_token = Some(token.clone());
            let dev = Device {
                id: random_b64(6),
                name: unique_name(&g.sessions, &wanted, None),
                connected_at: now,
                name_auto: true,
            };
            let key = token_key(&token);
            g.sessions.insert(key.clone(), dev.clone());
            (dev, key)
        };
        if let Err(e) = self.store.add_device(&SavedDevice {
            id: dev.id.clone(),
            name: dev.name.clone(),
            token_hash,
            paired_at: dev.connected_at,
            last_origin: String::new(),
            last_seen: None,
            name_auto: true,
        }) {
            tracing::error!("could not save a paired device: {e}");
        }
        self.emit(Event::Changed);
        Ok(dev)
    }

    pub fn deny(&self, id: &str) -> Result<(), CoreError> {
        {
            let mut g = self.lock();
            let r = g.requests.get_mut(id).ok_or(CoreError::NotFound)?;
            if r.state != ReqState::Pending {
                return Err(CoreError::Conflict("That request was already answered."));
            }
            r.state = ReqState::Denied;
        }
        self.emit(Event::Changed);
        Ok(())
    }

    pub fn cancel_request(&self, id: &str) -> Result<(), CoreError> {
        {
            let mut g = self.lock();
            let r = g.requests.get(id).ok_or(CoreError::NotFound)?;
            if r.state != ReqState::Pending {
                return Err(CoreError::Conflict("That request was already answered."));
            }
            g.requests.remove(id);
        }
        self.emit(Event::Changed);
        Ok(())
    }

    pub fn revoke(&self, device_id: &str) -> Result<(), CoreError> {
        {
            let mut g = self.lock();
            let before = g.sessions.len();
            g.sessions.retain(|_, d| d.id != device_id);
            g.last_origin.remove(device_id);
            for states in g.clips.values_mut() {
                states.remove(device_id);
            }
            if g.sessions.len() == before {
                return Err(CoreError::NotFound);
            }
        }
        if let Err(e) = self.store.remove_device(device_id) {
            tracing::error!("could not forget a removed device: {e}");
        }
        self.emit(Event::Revoked(device_id.to_string()));
        self.emit(Event::Changed);
        Ok(())
    }

    pub fn ask_to_secure(&self, device_id: &str) -> Result<(), CoreError> {
        if !self.lock().sessions.values().any(|d| d.id == device_id) {
            return Err(CoreError::NotFound);
        }
        if !self.is_connected(device_id) {
            return Err(CoreError::Conflict(
                "Open sharebhai on the phone, on this Wi-Fi. Then choose Secure this phone again.",
            ));
        }
        self.emit(Event::Secure(device_id.to_string()));
        Ok(())
    }

    pub fn rename_device(&self, device_id: &str, raw: &str) -> Result<Device, CoreError> {
        let name = tidy_name(raw);
        if name.is_empty() {
            return Err(CoreError::BadName);
        }
        self.set_device_name(device_id, &name, false)
            .ok_or(CoreError::NotFound)
    }

    pub fn suggest_device_name(&self, device_id: &str, raw: &str) -> Option<Device> {
        let name = tidy_name(raw);
        let auto = self
            .lock()
            .sessions
            .values()
            .any(|d| d.id == device_id && d.name_auto);
        if name.is_empty() || !auto {
            return None;
        }
        self.set_device_name(device_id, &name, true)
    }

    fn set_device_name(&self, device_id: &str, wanted: &str, auto: bool) -> Option<Device> {
        let dev = {
            let mut g = self.lock();
            let name = unique_name(&g.sessions, wanted, Some(device_id));
            let dev = g.sessions.values_mut().find(|d| d.id == device_id)?;
            if dev.name == name && dev.name_auto == auto {
                return Some(dev.clone());
            }
            dev.name = name;
            dev.name_auto = auto;
            dev.clone()
        };
        if let Err(e) = self.store.rename_device(&dev.id, &dev.name, auto) {
            tracing::error!("could not save a device name: {e}");
        }
        self.emit(Event::Renamed(dev.id.clone(), dev.name.clone()));
        self.emit(Event::Changed);
        Some(dev)
    }

    pub fn authenticate(&self, session_token: &str) -> Option<Device> {
        self.lock().sessions.get(&token_key(session_token)).cloned()
    }

    // ---- feed ----

    fn validate(text: &str) -> Result<(), CoreError> {
        if text.trim().is_empty() {
            Err(CoreError::Empty)
        } else if text.len() > MAX_TEXT_BYTES {
            Err(CoreError::TooLarge)
        } else {
            Ok(())
        }
    }

    fn push_item(
        &self,
        direction: Direction,
        text: String,
        from: Option<String>,
    ) -> Result<Item, CoreError> {
        let item = self
            .store
            .insert(direction, &text, from.as_deref(), now_ms())
            .map_err(|e| {
                tracing::error!("could not save an item: {e}");
                CoreError::Storage
            })?;
        self.lock().rev += 1;
        Ok(item)
    }

    /// The newest items plus every pinned one, oldest first.
    pub fn history(&self) -> Vec<Item> {
        self.store.window(MAX_FEED).unwrap_or_default()
    }

    /// What one phone may see: text for everyone, files only if they are its own.
    pub fn history_for(&self, device_id: &str) -> Vec<Item> {
        self.history()
            .into_iter()
            .filter(|i| i.file.is_none() || i.device_id.as_deref() == Some(device_id))
            .collect()
    }

    /// Text from a phone. Returns the item and whether the caller should also
    /// write it to the PC clipboard.
    pub fn phone_text(&self, device: &Device, text: String) -> Result<(Item, bool), CoreError> {
        Self::validate(&text)?;
        let to_clip = {
            let mut g = self.lock();
            g.last_phone_text = Some((text.clone(), now_ms()));
            g.settings.phone_clipboard_to_pc && self.cfg.clipboard
        };
        let item = self.push_item(Direction::PhoneToPc, text, Some(device.name.clone()))?;
        self.emit(Event::Item(item.clone()));
        self.emit(Event::Changed);
        Ok((item, to_clip))
    }

    /// Text typed on the PC page, or the manual "send clipboard" action.
    pub fn pc_text(&self, text: String) -> Result<Item, CoreError> {
        Self::validate(&text)?;
        self.lock().last_pushed = Some((text.clone(), now_ms()));
        let item = self.push_item(Direction::PcToPhone, text, None)?;
        self.track_clip(item.id);
        self.emit(Event::Item(item.clone()));
        self.emit(Event::Changed);
        Ok(item)
    }

    fn track_clip(&self, item_id: u64) {
        let mut g = self.lock();
        let states = g
            .sessions
            .values()
            .map(|d| (d.id.clone(), ClipState::Waiting))
            .collect();
        g.clips.insert(item_id, states);
        while g.clips.len() > MAX_CLIP_STATES {
            g.clips.pop_first();
        }
    }

    /// A phone reports what it did with a PC clip. Unknown clips and phones are ignored.
    pub fn clip_seen(&self, device_id: &str, item_id: u64, state: ClipState) {
        let changed = {
            let mut g = self.lock();
            match g.clips.get_mut(&item_id).and_then(|m| m.get_mut(device_id)) {
                Some(s) if state > *s => {
                    *s = state;
                    true
                }
                _ => false,
            }
        };
        if changed {
            self.emit(Event::Changed);
        }
    }

    /// Called by the clipboard watcher. Pushes only when the owner turned
    /// push on, and never echoes text that just came from a phone.
    pub fn on_pc_clipboard(&self, text: String) -> Option<Item> {
        Self::validate(&text).ok()?;
        {
            let mut g = self.lock();
            if !g.settings.pc_clipboard_push || g.sessions.is_empty() {
                return None;
            }
            // ponytail: text that a phone sent in the last 3 s is treated as our
            // own clipboard write and not pushed back. If the PC owner copies
            // different text within that window, only the echo check is wrong
            // for identical text. Upgrade trigger: tag our own writes with a
            // clipboard sequence number instead of comparing text.
            if let Some((t, at)) = &g.last_phone_text
                && *t == text
                && now_ms().saturating_sub(*at) < ECHO_WINDOW_MS
            {
                return None;
            }
            let now = now_ms();
            if let Some((t, at)) = &g.last_pushed
                && *t == text
                && now.saturating_sub(*at) < DEDUPE_WINDOW_MS
            {
                // Windows often fires several change events for one copy.
                return None;
            }
            g.last_pushed = Some((text.clone(), now));
        }
        let item = self.push_item(Direction::PcToPhone, text, None).ok()?;
        self.track_clip(item.id);
        self.emit(Event::Item(item.clone()));
        self.emit(Event::Changed);
        Some(item)
    }

    /// A PC copy that is marked private was neither stored nor sent. The page
    /// shows a quiet note for a moment.
    pub fn note_private_skip(&self) {
        self.lock().private_skip_at = now_ms();
        self.emit(Event::Changed);
    }

    /// Whether the clipboard watcher may read PC copies: push is on and a phone can receive them.
    pub fn clipboard_push_on(&self) -> bool {
        let g = self.lock();
        g.settings.pc_clipboard_push && !g.sessions.is_empty()
    }

    // ---- saved history ----

    fn changed(&self) {
        self.lock().rev += 1;
        self.emit(Event::Changed);
    }

    fn storage<T>(r: rusqlite::Result<T>) -> Result<T, CoreError> {
        r.map_err(|e| {
            tracing::error!("history storage error: {e}");
            CoreError::Storage
        })
    }

    pub fn search_items(&self, q: &Query) -> Result<Vec<Item>, CoreError> {
        Self::storage(self.store.search(q))
    }

    fn check_ids(ids: &[u64]) -> Result<(), CoreError> {
        if ids.len() > crate::store::MAX_IDS {
            Err(CoreError::Conflict("Too many items in one request"))
        } else {
            Ok(())
        }
    }

    /// Pin or unpin. Returns how many items changed.
    pub fn pin(&self, ids: &[u64], pinned: bool) -> Result<usize, CoreError> {
        Self::check_ids(ids)?;
        let n = Self::storage(self.store.set_pinned(ids, pinned))?;
        self.changed();
        Ok(n)
    }

    /// Put items on a board, or take them off (empty name).
    pub fn set_board(&self, ids: &[u64], board: &str) -> Result<usize, CoreError> {
        Self::check_ids(ids)?;
        let n = Self::storage(self.store.set_board(ids, clean_board(board).as_deref()))?;
        self.changed();
        Ok(n)
    }

    pub fn delete_items(&self, ids: &[u64]) -> Result<usize, CoreError> {
        Self::check_ids(ids)?;
        for id in ids {
            self.cancel_transfer(*id);
        }
        let n = Self::storage(self.store.delete(ids))?;
        for id in ids {
            self.remove_thumb(*id);
        }
        self.changed();
        Ok(n)
    }

    /// Delete everything unpinned. Pins stay. Returns how many were deleted.
    pub fn clear_unpinned(&self) -> Result<usize, CoreError> {
        let n = Self::storage(self.store.clear_unpinned())?;
        self.sweep_thumbs();
        self.changed();
        Ok(n)
    }

    /// Apply retention now. Called on start, when retention settings change,
    /// and every hour.
    pub fn prune(&self) -> usize {
        let s = self.settings();
        self.prune_at(now_ms(), s.retention_days, s.retention_count)
    }

    pub fn prune_at(&self, now: u64, days: u32, keep: u32) -> usize {
        match self.store.prune(now, days, keep) {
            Ok(0) => 0,
            Ok(n) => {
                self.sweep_thumbs();
                self.changed();
                n
            }
            Err(e) => {
                tracing::warn!("retention failed: {e}");
                0
            }
        }
    }

    pub fn today_count(&self) -> u64 {
        self.today_count_at(now_ms(), crate::shell::utc_offset_minutes())
    }

    pub fn today_count_at(&self, now: u64, utc_offset_minutes: i32) -> u64 {
        self.store
            .count_since(local_midnight_ms(now, utc_offset_minutes))
            .unwrap_or(0)
    }

    pub fn history_counts(&self) -> Counts {
        self.store.counts().unwrap_or(Counts {
            total: 0,
            unpinned: 0,
            pinned: 0,
            shelf: 0,
        })
    }

    // ---- settings and snapshot ----

    pub fn settings(&self) -> Settings {
        self.lock().settings
    }

    pub fn update_settings(&self, u: SettingsUpdate) -> Settings {
        let s = {
            let mut g = self.lock();
            if let Some(v) = u.pc_clipboard_push {
                g.settings.pc_clipboard_push = v;
            }
            if let Some(v) = u.phone_clipboard_to_pc {
                g.settings.phone_clipboard_to_pc = v;
            }
            if let Some(v) = u.retention_days {
                g.settings.retention_days = v.clamp(MIN_DAYS, MAX_DAYS);
            }
            if let Some(v) = u.retention_count {
                g.settings.retention_count = v.clamp(MIN_COUNT, MAX_COUNT);
            }
            if let Some(v) = u.explorer_menu {
                g.settings.explorer_menu = v;
                g.setting_retries.push(SystemSetting::ExplorerMenu);
            }
            if let Some(v) = u.start_with_windows {
                g.settings.start_with_windows = v;
                g.setting_retries.push(SystemSetting::StartWithWindows);
            }
            if let Some(v) = u.setup_done {
                g.settings.setup_done = v;
            }
            if let Some(v) = u.max_file_bytes {
                g.settings.max_file_bytes = v.clamp(MIN_FILE_BYTES, MAX_FILE_BYTES);
            }
            if let Some(v) = u.show_bhai {
                g.settings.show_bhai = v;
            }
            if let Some(v) = u.bhai_energy {
                g.settings.bhai_energy = v;
            }
            if let Some(v) = u.rotating_line {
                let r = &mut g.settings.rotating_line;
                r.last_item = v.last_item.unwrap_or(r.last_item);
                r.phones_here = v.phones_here.unwrap_or(r.phones_here);
                r.tips = v.tips.unwrap_or(r.tips);
                r.today = v.today.unwrap_or(r.today);
            }
            let now = now_ms();
            if let Some(v) = u.last_wink_at {
                g.settings.last_wink_at = v.min(now);
            }
            if let Some(v) = u.last_tip_at {
                g.settings.last_tip_at = v.min(now);
            }
            g.settings
        };
        let save = |k: &str, v: String| {
            if let Err(e) = self.store.set_setting(k, &v) {
                tracing::warn!("could not save a setting: {e}");
            }
        };
        save("pc_clipboard_push", (s.pc_clipboard_push as u8).to_string());
        save(
            "phone_clipboard_to_pc",
            (s.phone_clipboard_to_pc as u8).to_string(),
        );
        save("retention_days", s.retention_days.to_string());
        save("retention_count", s.retention_count.to_string());
        save("max_file_bytes", s.max_file_bytes.to_string());
        save("explorer_menu", (s.explorer_menu as u8).to_string());
        save(
            "start_with_windows",
            (s.start_with_windows as u8).to_string(),
        );
        save("setup_done", (s.setup_done as u8).to_string());
        save("lan_enabled", (s.lan_enabled as u8).to_string());
        save("show_bhai", (s.show_bhai as u8).to_string());
        save("bhai_energy", s.bhai_energy.as_str().to_string());
        save(
            "rotating_last_item",
            (s.rotating_line.last_item as u8).to_string(),
        );
        save(
            "rotating_phones_here",
            (s.rotating_line.phones_here as u8).to_string(),
        );
        save("rotating_tips", (s.rotating_line.tips as u8).to_string());
        save("rotating_today", (s.rotating_line.today as u8).to_string());
        save("last_wink_at", s.last_wink_at.to_string());
        save("last_tip_at", s.last_tip_at.to_string());
        if u.retention_days.is_some() || u.retention_count.is_some() {
            self.prune();
        }
        self.emit(Event::Changed);
        s
    }

    pub fn note_system_setting(
        &self,
        which: SystemSetting,
        wanted: bool,
        result: Result<(), String>,
    ) {
        {
            let mut g = self.lock();
            match result {
                Ok(()) => {
                    g.setting_errors.remove(&which);
                }
                Err(_) => {
                    g.setting_errors.insert(which, which.refusal(wanted));
                }
            }
        }
        self.emit(Event::Changed);
    }

    pub fn take_system_retry(&self, which: SystemSetting) -> bool {
        let mut g = self.lock();
        let before = g.setting_retries.len();
        g.setting_retries.retain(|w| *w != which);
        g.setting_retries.len() != before
    }

    pub fn lan_url(&self) -> String {
        let ip = self.lan_ip.unwrap_or(Ipv4Addr::LOCALHOST);
        format!("http://{ip}:{}/", self.port)
    }

    pub fn shown_lan_url(&self) -> String {
        if cfg!(debug_assertions)
            && let Ok(v) = std::env::var("SHAREBHAI_TEST_SHOWN_ADDRESS")
        {
            return format!("http://{}/", v.trim());
        }
        self.lan_url()
    }

    pub fn island_url(&self) -> String {
        format!("http://127.0.0.1:{}/island", self.port)
    }

    pub fn set_island_shape(&self, shape: crate::island::Shape) {
        *self.island.lock().unwrap_or_else(|e| e.into_inner()) = shape;
    }

    pub fn island_shape(&self) -> crate::island::Shape {
        self.island
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn pair_url(&self) -> String {
        format!("{}#t={}", self.lan_url(), self.lock().pairing.token)
    }

    pub fn warnings(&self) -> Vec<String> {
        let mut w = vec![
            "The network address opens only on a network Windows calls Private, unless you chose to share on a Public one. Use it only on a network you trust.".to_string(),
        ];
        w.push(if self.https.is_some() {
            "Phones that are not secured yet still use plain HTTP, so anyone on the same network can see their traffic. Secure each phone to move it to HTTPS.".to_string()
        } else {
            "Pages are served over plain HTTP. Anyone on the same network can see the traffic. To try HTTPS again, quit sharebhai from the tray and open it again.".to_string()
        });
        if let Some(note) = self.https.as_ref().and_then(|(t, _)| t.notice()) {
            w.push(note.to_string());
        }
        if let Some(why) = &self.https_error {
            let why = why.trim_end_matches('.');
            w.push(format!(
                "The secure (HTTPS) address is not running, so phones can only use plain HTTP. {why}. To try again, quit sharebhai from the tray and open it again."
            ));
        }
        if let Some(why) = &self.store_error {
            let why = why.trim_end_matches('.');
            w.push(format!(
                "History cannot be saved, so it will be lost when sharebhai quits. {why}. Free some disk space, then quit sharebhai from the tray and open it again."
            ));
        }
        if self.lan_ip.is_none() {
            w.push("No local network address was found. The phone address will not work until this PC is on Wi-Fi or Ethernet.".to_string());
        }
        w
    }

    pub fn snapshot(&self) -> serde_json::Value {
        let now = now_ms();
        let (
            pending,
            devices,
            settings,
            expires,
            rev,
            private_skip,
            notice,
            lan,
            (public_now, public_blocked),
            clips,
            setting_errors,
            send_result,
        ) = {
            let g = self.lock();
            let mut pending: Vec<PendingView> = g
                .requests
                .iter()
                .filter(|(_, r)| {
                    r.state == ReqState::Pending && now < r.created_at + REQUEST_TTL_MS
                })
                .map(|(id, r)| PendingView {
                    id: id.clone(),
                    device_name: r.device_name.clone(),
                    code: r.code.clone(),
                    created_at: r.created_at,
                })
                .collect();
            pending.sort_by_key(|p| p.created_at);
            let mut devices: Vec<serde_json::Value> = {
                let mut v: Vec<&Device> = g.sessions.values().collect();
                v.sort_by_key(|d| d.connected_at);
                v.iter()
                    .map(|d| {
                        let secure = g
                            .last_origin
                            .get(&d.id)
                            .is_some_and(|o| o.starts_with("https://"));
                        serde_json::json!({
                            "id": d.id, "name": d.name,
                            "connectedAt": d.connected_at, "secure": secure,
                            "nameAuto": d.name_auto,
                            "connected": self.is_connected(&d.id),
                        })
                    })
                    .collect()
            };
            devices.sort_by_key(|d| {
                (
                    d["connectedAt"].as_u64(),
                    d["name"].as_str().map(str::to_string),
                )
            });
            (
                pending,
                devices,
                g.settings,
                g.pairing.expires_at,
                g.rev,
                g.private_skip_at,
                g.notice.clone(),
                g.lan.clone(),
                (g.public_now, g.public_blocked),
                serde_json::json!(g.clips),
                g.setting_errors
                    .iter()
                    .map(|(k, v)| (k.json_key().to_string(), serde_json::json!(v)))
                    .collect::<serde_json::Map<_, _>>(),
                g.send_result.clone(),
            )
        };
        let feed = self.history();
        let boards: Vec<serde_json::Value> = self
            .store
            .boards()
            .unwrap_or_default()
            .into_iter()
            .map(|(name, count)| serde_json::json!({ "name": name, "count": count }))
            .collect();
        serde_json::json!({
            "lanUrl": self.shown_lan_url(),
            "pairUrl": self.pair_url(),
            "pairingExpiresAt": expires,
            "pending": pending,
            "devices": devices,
            "feed": feed,
            "pcClipboardPush": settings.pc_clipboard_push,
            "clips": clips,
            "phoneClipboardToPc": settings.phone_clipboard_to_pc,
            "retentionDays": settings.retention_days,
            "retentionCount": settings.retention_count,
            "maxFileBytes": settings.max_file_bytes,
            "explorerMenu": settings.explorer_menu,
            "startWithWindows": settings.start_with_windows,
            "setupDone": settings.setup_done,
            "lanEnabled": settings.lan_enabled,
            "showBhai": settings.show_bhai,
            "bhaiEnergy": settings.bhai_energy,
            "rotatingLine": settings.rotating_line,
            "lastWinkAt": settings.last_wink_at,
            "lastTipAt": settings.last_tip_at,
            "todayCount": self.today_count(),
            "settingErrors": setting_errors,
            "sendOutcome": {
                "id": send_result.id,
                "kind": match (send_result.id, send_result.failed) {
                    (0, _) => "none",
                    (_, true) => "failed",
                    (_, false) => "sent",
                },
                "text": send_result.text,
                "itemId": send_result.item,
            },
            "lan": { "open": lan.0, "bound": lan.1, "error": lan.2, "public": public_now, "publicBlocked": public_blocked },
            "notice": { "id": notice.0, "text": notice.1 },
            "pick": self.pick_view(),
            "receiveDir": self.receive_dir().to_string_lossy(),
            "transfers": self.active_transfers(),
            "historyRev": rev,
            "historyCounts": self.history_counts(),
            "boards": boards,
            "privateSkippedAt": private_skip,
            "httpsUrl": self.https_url(),
            "serverWarnings": self.warnings(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> Core {
        Core::new(
            Config {
                clipboard: false,
                ..Config::default()
            },
            8787,
            None,
        )
    }

    fn token(c: &Core) -> String {
        c.pair_url().split("#t=").nth(1).unwrap().to_string()
    }

    #[test]
    fn wrong_token_is_refused() {
        let c = core();
        assert!(matches!(c.pair("nope", "x"), Err(CoreError::BadToken(_))));
    }

    #[test]
    fn expired_token_is_refused() {
        let c = Core::new(
            Config {
                pairing_ttl: Duration::ZERO,
                clipboard: false,
                receive_dir: None,
                store_path: None,
            },
            1,
            None,
        );
        let t = token(&c);
        assert_eq!(
            c.pair(&t, "x"),
            Err(CoreError::BadToken("This code has expired"))
        );
    }

    fn expire_the_shown_code(c: &Core) -> u64 {
        let at = now_ms() - 1;
        c.lock().pairing.expires_at = at;
        at
    }

    #[test]
    fn a_code_lasts_two_minutes_and_is_not_renewed_by_itself() {
        assert_eq!(PAIRING_TTL, Duration::from_secs(120));
        let c = core();
        let left = c.snapshot()["pairingExpiresAt"].as_u64().unwrap() - now_ms();
        assert!(left > 119_000 && left <= 120_000, "{left}");
        let shown = token(&c);
        let at = expire_the_shown_code(&c);
        assert_eq!(
            c.pair(&shown, "a"),
            Err(CoreError::BadToken("This code has expired"))
        );
        assert_eq!(token(&c), shown, "the shown code stays the expired one");
        assert_eq!(c.snapshot()["pairingExpiresAt"].as_u64().unwrap(), at);
    }

    #[test]
    fn a_new_code_replaces_the_expired_one() {
        let c = core();
        let old = token(&c);
        expire_the_shown_code(&c);
        c.refresh_pairing();
        assert_ne!(token(&c), old);
        assert!(matches!(c.pair(&old, "a"), Err(CoreError::BadToken(_))));
        let left = c.snapshot()["pairingExpiresAt"].as_u64().unwrap() - now_ms();
        assert!(left > 119_000, "the new code has its own two minutes");
        assert!(c.pair(&token(&c), "a").is_ok());
    }

    #[test]
    fn a_waiting_request_outlives_the_code_that_made_it() {
        let c = core();
        let (id, _) = c.pair(&token(&c), "Pixel 8").unwrap();
        expire_the_shown_code(&c);
        assert_eq!(c.poll(&id).unwrap().state, PollState::Pending);
        assert_eq!(c.snapshot()["pending"].as_array().unwrap().len(), 1);
        assert!(c.approve(&id).is_ok(), "the PC can still allow it");
    }

    #[test]
    fn reused_token_is_refused() {
        let c = core();
        let t = token(&c);
        assert!(c.pair(&t, "a").is_ok());
        assert!(matches!(c.pair(&t, "b"), Err(CoreError::BadToken(_))));
    }

    #[test]
    fn refresh_invalidates_old_token() {
        let c = core();
        let old = token(&c);
        c.refresh_pairing();
        assert!(matches!(c.pair(&old, "a"), Err(CoreError::BadToken(_))));
        assert!(c.pair(&token(&c), "a").is_ok());
    }

    #[test]
    fn pending_is_capped_at_three() {
        let c = core();
        for _ in 0..MAX_PENDING {
            c.pair(&token(&c), "p").unwrap();
        }
        assert_eq!(c.pair(&token(&c), "p"), Err(CoreError::TooManyPending));
    }

    #[test]
    fn http_warning_without_https_says_all_traffic_is_plain() {
        let w = core().warnings();
        assert!(
            w.iter()
                .any(|s| s.starts_with("Pages are served over plain HTTP"))
        );
        assert!(!w.iter().any(|s| s.contains("not secured yet")));
    }

    #[test]
    fn the_secure_info_says_whether_this_pc_has_a_wi_fi_address() {
        let tls = crate::tls::Tls::in_memory(&[]).unwrap();
        let offline = core().with_https(tls.clone(), 8443);
        assert_eq!(offline.secure_info().unwrap()["hasAddress"], false);
        let online = Core::new(
            Config {
                clipboard: false,
                ..Config::default()
            },
            8787,
            Some(Ipv4Addr::new(192, 168, 1, 24)),
        )
        .with_https(tls, 8443);
        let info = online.secure_info().unwrap();
        assert_eq!(info["hasAddress"], true);
        assert_eq!(info["httpsUrl"], "https://192.168.1.24:8443/");
    }

    #[test]
    fn http_warning_with_https_names_only_unsecured_phones() {
        let tls = crate::tls::Tls::in_memory(&[]).unwrap();
        let w = core().with_https(tls, 8443).warnings();
        assert!(
            !w.iter()
                .any(|s| s.starts_with("Pages are served over plain HTTP"))
        );
        assert!(
            w.iter()
                .any(|s| s.contains("not secured yet still use plain HTTP"))
        );
        assert!(
            w.iter()
                .any(|s| s.contains("only on a network Windows calls Private"))
        );
    }

    #[test]
    fn code_is_four_digits() {
        for _ in 0..200 {
            let c = new_code();
            assert_eq!(c.len(), 4);
            assert!(c.bytes().all(|b| b.is_ascii_digit()));
        }
    }

    #[test]
    fn session_token_format() {
        let t = new_session_token();
        assert_eq!(t.len(), 43);
        assert_eq!(URL_SAFE_NO_PAD.decode(&t).unwrap().len(), 32);
        assert_ne!(t, new_session_token());
    }

    #[test]
    fn session_token_is_delivered_once() {
        let c = core();
        let (id, _) = c.pair(&token(&c), "p").unwrap();
        assert_eq!(c.poll(&id).unwrap().state, PollState::Pending);
        c.approve(&id).unwrap();
        let first = c.poll(&id).unwrap();
        let tok = first.session_token.unwrap();
        assert!(c.authenticate(&tok).is_some());
        let second = c.poll(&id).unwrap();
        assert_eq!(second.state, PollState::Approved);
        assert!(second.session_token.is_none());
    }

    #[test]
    fn denied_and_revoked() {
        let c = core();
        let (id, _) = c.pair(&token(&c), "p").unwrap();
        c.deny(&id).unwrap();
        assert_eq!(c.poll(&id).unwrap().state, PollState::Denied);
        let (id, _) = c.pair(&token(&c), "p").unwrap();
        let dev = c.approve(&id).unwrap();
        let tok = c.poll(&id).unwrap().session_token.unwrap();
        c.revoke(&dev.id).unwrap();
        assert!(c.authenticate(&tok).is_none());
    }

    fn secure_core() -> Core {
        core().with_https(crate::tls::Tls::in_memory(&[]).unwrap(), 8443)
    }

    fn paired(c: &Core) -> String {
        let (id, _) = c.pair(&token(c), "p").unwrap();
        c.approve(&id).unwrap();
        c.poll(&id).unwrap().session_token.unwrap()
    }

    #[test]
    fn handoff_returns_the_same_device_once() {
        let c = secure_core();
        let tok = paired(&c);
        let dev = c.authenticate(&tok).unwrap();
        let code = c.create_handoff_at(&tok, 1_000).unwrap();
        let (got, d) = c.claim_handoff_at(&code, 2_000).unwrap();
        assert_eq!((got, d.id), (tok, dev.id));
        assert_eq!(
            c.claim_handoff_at(&code, 2_001),
            Err(CoreError::BadToken("Unknown or already used code"))
        );
        assert_eq!(c.snapshot()["devices"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn handoff_expires_after_60_seconds() {
        let c = secure_core();
        let tok = paired(&c);
        let code = c.create_handoff_at(&tok, 1_000).unwrap();
        assert_eq!(
            c.claim_handoff_at(&code, 1_000 + HANDOFF_TTL_MS),
            Err(CoreError::BadToken("This code has expired"))
        );
        // An expired code is spent too.
        assert!(c.claim_handoff_at(&code, 1_001).is_err());
        let code = c.create_handoff_at(&tok, 1_000).unwrap();
        assert!(
            c.claim_handoff_at(&code, 1_000 + HANDOFF_TTL_MS - 1)
                .is_ok()
        );
    }

    #[test]
    fn handoff_needs_a_live_session_and_https() {
        assert!(core().create_handoff("x").is_err());
        let c = secure_core();
        assert!(c.create_handoff("not a session").is_err());
        let tok = paired(&c);
        let code = c.create_handoff_at(&tok, 1_000).unwrap();
        let id = c.authenticate(&tok).unwrap().id;
        c.revoke(&id).unwrap();
        assert!(c.claim_handoff_at(&code, 1_001).is_err());
        assert!(c.claim_handoff_at("made up", 1_001).is_err());
    }

    #[test]
    fn devices_report_secure_by_last_origin() {
        let c = secure_core();
        let tok = paired(&c);
        let id = c.authenticate(&tok).unwrap().id;
        assert_eq!(c.devices_secure()[0]["secure"], false);
        c.note_origin(&id, Some("https://192.168.1.2:8443"));
        assert_eq!(c.devices_secure()[0]["secure"], true);
        assert_eq!(c.snapshot()["devices"][0]["secure"], true);
        c.note_origin(&id, Some("http://192.168.1.2:8787"));
        assert_eq!(c.devices_secure()[0]["secure"], false);
        c.note_origin(&id, Some("https://x"));
        c.clear_secure_flags();
        assert_eq!(c.devices_secure()[0]["secure"], false);
    }

    fn pair_named(c: &Core, name: &str) -> (String, Device) {
        let (id, _) = c.pair(&token(c), name).unwrap();
        let dev = c.approve(&id).unwrap();
        (c.poll(&id).unwrap().session_token.unwrap(), dev)
    }

    fn names(c: &Core) -> Vec<String> {
        c.snapshot()["devices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn two_phones_with_the_same_name_are_told_apart() {
        let c = core();
        pair_named(&c, "Android phone");
        pair_named(&c, "Android phone");
        pair_named(&c, "android phone");
        let mut found = names(&c);
        found.sort();
        assert_eq!(
            found,
            ["Android phone", "Android phone 2", "android phone 3"]
        );
    }

    #[test]
    fn a_pc_rename_is_saved_cleaned_and_stops_automatic_names() {
        let path = history_file("rename");
        let c = reopened(&path);
        let (tok, dev) = pair_named(&c, "Android phone");
        assert!(dev.name_auto);
        let renamed = c.rename_device(&dev.id, "  Asha\u{7} phone  ").unwrap();
        assert_eq!(renamed.name, "Asha phone");
        assert!(!renamed.name_auto);
        assert_eq!(c.snapshot()["devices"][0]["name"], "Asha phone");
        assert!(c.suggest_device_name(&dev.id, "Pixel 8").is_none());
        drop(c);
        let c = reopened(&path);
        let again = c.authenticate(&tok).unwrap();
        assert_eq!(again.name, "Asha phone");
        assert!(!again.name_auto);
    }

    #[test]
    fn a_rename_refuses_unknown_phones_and_empty_names() {
        let c = core();
        let (_, dev) = pair_named(&c, "p");
        assert!(matches!(
            c.rename_device("nope", "x"),
            Err(CoreError::NotFound)
        ));
        for bad in ["", "   ", "\u{7}\u{8}"] {
            assert!(matches!(
                c.rename_device(&dev.id, bad),
                Err(CoreError::BadName)
            ));
        }
        assert_eq!(names(&c), ["p"]);
        let long = "x".repeat(200);
        assert_eq!(c.rename_device(&dev.id, &long).unwrap().name.len(), 64);
    }

    #[test]
    fn a_rename_to_a_taken_name_gets_a_number_but_keeping_your_own_name_does_not() {
        let c = core();
        let (_, a) = pair_named(&c, "Asha");
        let (_, b) = pair_named(&c, "Ben");
        assert_eq!(c.rename_device(&b.id, "Asha").unwrap().name, "Asha 2");
        assert_eq!(c.rename_device(&a.id, "Asha").unwrap().name, "Asha");
        assert_eq!(c.rename_device(&b.id, "Asha 2").unwrap().name, "Asha 2");
        let long = "y".repeat(64);
        c.rename_device(&a.id, &long).unwrap();
        let second = c.rename_device(&b.id, &long).unwrap();
        assert_eq!(second.name.chars().count(), 64);
        assert!(second.name.ends_with(" 2"));
    }

    #[test]
    fn a_phone_can_improve_its_own_automatic_name_once_it_knows_its_model() {
        let c = core();
        pair_named(&c, "Pixel 8");
        let (_, dev) = pair_named(&c, "Android phone");
        let better = c.suggest_device_name(&dev.id, "Pixel 8").unwrap();
        assert_eq!(better.name, "Pixel 8 2");
        assert!(better.name_auto);
        let better = c.suggest_device_name(&dev.id, "Pixel 9").unwrap();
        assert_eq!(better.name, "Pixel 9");
        assert_eq!(
            c.suggest_device_name(&dev.id, "Pixel 9").unwrap().name,
            "Pixel 9"
        );
        assert!(c.suggest_device_name(&dev.id, "  ").is_none());
        assert_eq!(names(&c), ["Pixel 8", "Pixel 9"]);
    }

    fn history_file(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "sharebhai-core-{name}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d.join("history.db")
    }

    fn reopened(path: &std::path::Path) -> Core {
        core().with_store(Store::open(path).unwrap())
    }

    #[test]
    fn paired_phones_survive_a_restart() {
        let path = history_file("restart");
        let (tok, id) = {
            let c = reopened(&path);
            let tok = paired(&c);
            let id = c.authenticate(&tok).unwrap().id;
            c.note_origin(&id, Some("https://192.168.1.2:8443"));
            (tok, id)
        };
        let c = reopened(&path);
        let dev = c.authenticate(&tok).expect("the phone is still paired");
        assert_eq!(dev.id, id);
        assert_eq!(dev.name, "p");
        assert_eq!(c.devices_secure()[0]["secure"], true);
        assert_eq!(c.snapshot()["devices"][0]["name"], "p");
    }

    #[test]
    fn a_removed_phone_stays_removed_after_a_restart() {
        let path = history_file("revoke");
        let tok = {
            let c = reopened(&path);
            let tok = paired(&c);
            let id = c.authenticate(&tok).unwrap().id;
            c.revoke(&id).unwrap();
            tok
        };
        assert!(reopened(&path).authenticate(&tok).is_none());
    }

    #[test]
    fn cleared_secure_flags_stay_cleared_after_a_restart() {
        let path = history_file("clear");
        {
            let c = reopened(&path);
            let tok = paired(&c);
            let id = c.authenticate(&tok).unwrap().id;
            c.note_origin(&id, Some("https://192.168.1.2:8443"));
            c.clear_secure_flags();
        }
        assert_eq!(reopened(&path).devices_secure()[0]["secure"], false);
    }

    #[test]
    fn session_tokens_are_never_written_to_disk() {
        let path = history_file("hashed");
        let tok = {
            let c = reopened(&path);
            paired(&c)
        };
        let s = Store::open(&path).unwrap();
        let saved = s.devices().unwrap();
        assert_eq!(saved.len(), 1);
        assert_ne!(saved[0].token_hash, tok);
        assert!(!saved[0].token_hash.contains(&tok));
        drop(s);
        let dir = path.parent().unwrap();
        for entry in std::fs::read_dir(dir).unwrap() {
            let bytes = std::fs::read(entry.unwrap().path()).unwrap();
            assert!(
                !bytes.windows(tok.len()).any(|w| w == tok.as_bytes()),
                "a session token was found in a file on disk"
            );
        }
    }

    #[test]
    fn feed_is_capped() {
        let c = core();
        for i in 0..(MAX_FEED + 25) {
            c.pc_text(format!("m{i}")).unwrap();
        }
        let h = c.history();
        assert_eq!(h.len(), MAX_FEED);
        assert_eq!(h[0].text, "m25");
    }

    #[test]
    fn text_size_and_empty_rules() {
        let c = core();
        assert!(matches!(c.pc_text("   ".into()), Err(CoreError::Empty)));
        assert!(c.pc_text("a".repeat(MAX_TEXT_BYTES)).is_ok());
        assert!(matches!(
            c.pc_text("a".repeat(MAX_TEXT_BYTES + 1)),
            Err(CoreError::TooLarge)
        ));
    }

    #[test]
    fn clipboard_push_is_on_by_default_once_a_phone_is_paired() {
        let c = core();
        assert!(c.settings().pc_clipboard_push);
        assert!(
            c.on_pc_clipboard("before any phone".into()).is_none(),
            "with no phone paired, PC copies are not kept"
        );
        paired(&c);
        assert!(c.on_pc_clipboard("hello".into()).is_some());
        c.update_settings(SettingsUpdate {
            pc_clipboard_push: Some(false),
            ..SettingsUpdate::default()
        });
        assert!(c.on_pc_clipboard("switched off".into()).is_none());
    }

    #[test]
    fn a_saved_choice_to_turn_push_off_is_kept() {
        let path = history_file("push-off");
        {
            let c = reopened(&path);
            c.update_settings(SettingsUpdate {
                pc_clipboard_push: Some(false),
                ..SettingsUpdate::default()
            });
        }
        assert!(!reopened(&path).settings().pc_clipboard_push);
        assert!(
            reopened(&history_file("push-new"))
                .settings()
                .pc_clipboard_push
        );
    }

    #[test]
    fn start_with_windows_is_on_by_default_and_a_choice_is_kept() {
        assert!(core().settings().start_with_windows);
        assert_eq!(core().snapshot()["startWithWindows"], true);
        let path = history_file("startup");
        {
            let c = reopened(&path);
            c.update_settings(SettingsUpdate {
                start_with_windows: Some(false),
                ..SettingsUpdate::default()
            });
        }
        let c = reopened(&path);
        assert!(!c.settings().start_with_windows);
        assert_eq!(c.snapshot()["startWithWindows"], false);
    }

    #[test]
    fn clipboard_push_does_not_echo() {
        let c = core();
        paired(&c);
        assert!(c.on_pc_clipboard("hello".into()).is_some());
        assert!(c.on_pc_clipboard("hello".into()).is_none());
        let dev = Device {
            id: "d".into(),
            name: "p".into(),
            connected_at: 0,
            name_auto: true,
        };
        c.phone_text(&dev, "from phone".into()).unwrap();
        assert!(c.on_pc_clipboard("from phone".into()).is_none());
        assert!(c.on_pc_clipboard("other".into()).is_some());
    }

    fn clip_state(c: &Core, item: u64, device: &str) -> serde_json::Value {
        c.snapshot()["clips"][item.to_string()][device].clone()
    }

    #[test]
    fn each_pc_clip_tracks_its_state_per_phone() {
        let c = core();
        let a = c.authenticate(&paired(&c)).unwrap().id;
        let b = c.authenticate(&paired(&c)).unwrap().id;
        let item = c.pc_text("hi".into()).unwrap();
        assert_eq!(clip_state(&c, item.id, &a), "waiting");
        assert_eq!(clip_state(&c, item.id, &b), "waiting");
        c.clip_seen(&a, item.id, ClipState::Synced);
        c.clip_seen(&b, item.id, ClipState::Copied);
        c.clip_seen(&b, item.id, ClipState::Synced);
        assert_eq!(clip_state(&c, item.id, &a), "synced");
        assert_eq!(
            clip_state(&c, item.id, &b),
            "copied",
            "a state never goes back"
        );
        c.revoke(&b).unwrap();
        assert!(clip_state(&c, item.id, &b).is_null());
    }

    #[test]
    fn clip_state_ignores_unknown_items_phones_and_phone_text() {
        let c = core();
        let a = c.authenticate(&paired(&c)).unwrap().id;
        c.clip_seen(&a, 424_242, ClipState::Copied);
        c.clip_seen("nobody", 424_242, ClipState::Copied);
        let dev = c.authenticate(&paired(&c)).unwrap();
        let (from_phone, _) = c.phone_text(&dev, "from phone".into()).unwrap();
        c.clip_seen(&a, from_phone.id, ClipState::Copied);
        let clips = c.snapshot()["clips"].clone();
        assert_eq!(clips, serde_json::json!({}));
    }

    #[test]
    fn clip_states_are_kept_for_recent_clips_only() {
        let c = core();
        let a = c.authenticate(&paired(&c)).unwrap().id;
        let first = c.pc_text("first".into()).unwrap();
        for i in 0..MAX_CLIP_STATES {
            c.pc_text(format!("m{i}")).unwrap();
        }
        assert!(clip_state(&c, first.id, &a).is_null());
        assert_eq!(
            c.snapshot()["clips"].as_object().unwrap().len(),
            MAX_CLIP_STATES
        );
    }

    fn utc_ms(y: i32, m: u8, d: u8, h: u8, min: u8) -> u64 {
        let date = time::Date::from_calendar_date(y, time::Month::try_from(m).unwrap(), d).unwrap();
        let t = date.with_hms(h, min, 0).unwrap().assume_utc();
        t.unix_timestamp() as u64 * 1000
    }

    #[test]
    fn local_midnight_follows_the_utc_offset() {
        let now = utc_ms(2026, 12, 11, 2, 0);
        assert_eq!(local_midnight_ms(now, 330), utc_ms(2026, 12, 10, 18, 30));
        assert_eq!(local_midnight_ms(now, -480), utc_ms(2026, 12, 10, 8, 0));
        assert_eq!(local_midnight_ms(now, 0), utc_ms(2026, 12, 11, 0, 0));
        assert_eq!(
            local_midnight_ms(utc_ms(2026, 12, 11, 18, 30), 330),
            utc_ms(2026, 12, 11, 18, 30),
            "exactly local midnight is the start of the new day"
        );
    }

    #[test]
    fn today_counts_items_of_both_directions_since_local_midnight() {
        let c = core();
        let midnight = utc_ms(2026, 12, 10, 18, 30);
        let now = utc_ms(2026, 12, 11, 4, 0);
        assert_eq!(
            c.today_count_at(now, 330),
            0,
            "an empty history is zero, not invented"
        );
        c.store
            .insert(
                Direction::PhoneToPc,
                "yesterday late",
                Some("p"),
                midnight - 1,
            )
            .unwrap();
        c.store
            .insert(Direction::PhoneToPc, "from phone", Some("p"), midnight)
            .unwrap();
        c.store
            .insert(Direction::PcToPhone, "to phone", None, now - 1000)
            .unwrap();
        c.store
            .insert_file(
                Direction::PcToPhone,
                "a.txt",
                1,
                "text/plain",
                std::path::Path::new("a.txt"),
                "done",
                None,
                now,
            )
            .unwrap();
        assert_eq!(c.today_count_at(now, 330), 3);
        assert_eq!(
            c.today_count_at(now, 0),
            2,
            "the same history by UTC midnight"
        );
    }

    #[test]
    fn bhai_settings_have_defaults_and_survive_a_restart() {
        let c = core();
        let s = c.settings();
        assert!(s.show_bhai);
        assert_eq!(s.bhai_energy, BhaiEnergy::Calm);
        assert_eq!(
            s.rotating_line,
            RotatingLine {
                last_item: true,
                phones_here: true,
                tips: true,
                today: false
            }
        );
        assert_eq!((s.last_wink_at, s.last_tip_at), (0, 0));
        let snap = c.snapshot();
        assert_eq!(snap["showBhai"], true);
        assert_eq!(snap["bhaiEnergy"], "calm");
        assert_eq!(snap["rotatingLine"]["today"], false);
        assert_eq!(snap["todayCount"], 0);

        let path = history_file("bhai");
        let wink = now_ms() - 5000;
        {
            let c = reopened(&path);
            c.update_settings(SettingsUpdate {
                show_bhai: Some(false),
                bhai_energy: Some(BhaiEnergy::Still),
                rotating_line: Some(RotatingLineUpdate {
                    tips: Some(false),
                    today: Some(true),
                    ..RotatingLineUpdate::default()
                }),
                last_wink_at: Some(wink),
                last_tip_at: Some(now_ms() + 10_000_000),
                ..SettingsUpdate::default()
            });
        }
        let s = reopened(&path).settings();
        assert!(!s.show_bhai);
        assert_eq!(s.bhai_energy, BhaiEnergy::Still);
        assert_eq!(
            s.rotating_line,
            RotatingLine {
                last_item: true,
                phones_here: true,
                tips: false,
                today: true
            }
        );
        assert_eq!(s.last_wink_at, wink);
        assert!(
            s.last_tip_at <= now_ms(),
            "a time in the future is held to now"
        );
    }

    #[test]
    fn the_settings_route_body_reads_bhai_fields() {
        let u: SettingsUpdate = serde_json::from_str(
            r#"{"showBhai":false,"bhaiEnergy":"lively","rotatingLine":{"today":true},"lastWinkAt":5}"#,
        )
        .unwrap();
        assert_eq!(u.show_bhai, Some(false));
        assert_eq!(u.bhai_energy, Some(BhaiEnergy::Lively));
        assert_eq!(u.rotating_line.unwrap().today, Some(true));
        assert!(serde_json::from_str::<SettingsUpdate>(r#"{"bhaiEnergy":"wild"}"#).is_err());
    }
}
