//! File transfers: a phone sending a file to this PC, and this PC offering a
//! file to a phone. The bytes move over HTTP (see server.rs); this module owns
//! the rules: where a file may land, that it never replaces another, which
//! device may fetch what, and how progress is counted.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use super::*;
use crate::files;
use crate::shell;
use crate::store::FileRef;

const MAX_ACTIVE_RECEIVES: usize = 8;
const TICKET_TTL_MS: u64 = 10 * 60 * 1000;
const MAX_TICKETS: usize = 100;
const PROGRESS_EVERY: Duration = Duration::from_millis(200);
/// Free space that must remain after a file is accepted.
const SPACE_RESERVE: u64 = 64 * 1024 * 1024;

/// Where a transfer stands. Sent to the PC page and to the phone concerned.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferView {
    /// The history item this is about.
    pub id: u64,
    pub device_id: String,
    pub direction: Direction,
    pub name: String,
    pub size: u64,
    pub done: u64,
    /// receiving, sending, offered, done, failed or cancelled.
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub struct Active {
    view: TransferView,
    cancel: Arc<AtomicBool>,
    last_emit: Instant,
}

pub struct Ticket {
    device_id: String,
    item: u64,
    expires: u64,
}

/// A phone upload that has been accepted. The caller streams into `file`.
pub struct Upload {
    pub id: u64,
    pub file: std::fs::File,
    pub cancel: Arc<AtomicBool>,
}

/// Who an offered file is for.
#[derive(Clone, Debug)]
pub enum Targets {
    All,
    Devices(Vec<String>),
}

/// One phone download in progress. Counts the bytes handed out; when it is
/// dropped (finished or the phone went away) the item settles by itself.
pub struct Download {
    core: Arc<Core>,
    view: TransferView,
    prior: String,
    start: u64,
    sent: u64,
    last_emit: Instant,
    pub cancel: Arc<AtomicBool>,
}

impl Download {
    /// Count bytes just sent.
    pub fn add(&mut self, n: usize) {
        self.sent += n as u64;
        let end = (self.start + self.sent).min(self.view.size);
        if end > self.view.done {
            self.view.done = end;
        }
        if self.last_emit.elapsed() >= PROGRESS_EVERY {
            self.last_emit = Instant::now();
            self.core.update_transfer(&self.view);
        }
    }
}

impl Drop for Download {
    fn drop(&mut self) {
        let complete = self.start + self.sent >= self.view.size;
        // A finished download is done. An interrupted one goes back to what it
        // was, so the phone can resume it.
        let state: &'static str = if complete || self.prior == "done" {
            "done"
        } else {
            "offered"
        };
        self.core.transfers_lock().remove(&self.view.id);
        let _ = self.core.store.set_file_state(self.view.id, state);
        if complete {
            self.core.item_delivered(self.view.id);
        }
        let mut v = self.view.clone();
        v.state = state;
        self.core.emit(Event::Progress(v));
        self.core.changed();
    }
}

impl Core {
    fn transfers_lock(&self) -> MutexGuard<'_, HashMap<u64, Active>> {
        self.transfers.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn receive_dir(&self) -> PathBuf {
        self.lock().receive_dir.clone()
    }

    /// Choose where received files go. It must be a full path to a folder
    /// that exists or can be created.
    pub fn set_receive_dir(&self, dir: &str) -> Result<(), CoreError> {
        // Components rebuilds the path with this system's separators, so a
        // folder typed with / still gives paths the shell understands.
        let path: PathBuf = PathBuf::from(dir.trim()).components().collect();
        if !path.is_absolute() {
            return Err(CoreError::Conflict("Give the full path of a folder"));
        }
        let usable = std::fs::create_dir_all(&path).is_ok() && path.is_dir();
        if !usable {
            return Err(CoreError::Conflict(
                "That folder cannot be used. Choose a folder you can write to.",
            ));
        }
        self.lock().receive_dir = path.clone();
        if let Err(e) = self
            .store
            .set_setting("receive_dir", &path.to_string_lossy())
        {
            tracing::warn!("could not save the receive folder: {e}");
        }
        self.changed();
        Ok(())
    }

    pub fn mark_connected(&self, device_id: &str, up: bool) {
        {
            let mut m = self.connected.lock().unwrap_or_else(|e| e.into_inner());
            let n = m.entry(device_id.to_string()).or_insert(0);
            if up {
                *n += 1;
            } else {
                *n = n.saturating_sub(1);
            }
            if *n == 0 {
                m.remove(device_id);
            }
        }
        self.emit(Event::Changed);
    }

    pub fn is_connected(&self, device_id: &str) -> bool {
        self.connected
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(device_id)
    }

    pub fn active_transfers(&self) -> Vec<TransferView> {
        let mut v: Vec<TransferView> = self
            .transfers_lock()
            .values()
            .map(|a| a.view.clone())
            .collect();
        v.sort_by_key(|t| t.id);
        v
    }

    fn update_transfer(&self, view: &TransferView) {
        self.emit(Event::Progress(view.clone()));
    }

    // ---- phone to PC ----

    /// Check a phone's upload and open its half file. The file is only named
    /// for what the phone says; where it lands is decided here.
    pub fn begin_upload(
        &self,
        device: &Device,
        raw_name: &str,
        size: u64,
    ) -> Result<Upload, CoreError> {
        if size == 0 {
            return Err(CoreError::Conflict(
                "That file is empty. Choose another file.",
            ));
        }
        let (max, dir) = {
            let g = self.lock();
            (g.settings.max_file_bytes, g.receive_dir.clone())
        };
        if size > max {
            return Err(CoreError::FileTooLarge);
        }
        let receiving = self
            .transfers_lock()
            .values()
            .filter(|a| a.view.state == "receiving")
            .count();
        if receiving >= MAX_ACTIVE_RECEIVES {
            return Err(CoreError::Conflict(
                "Too many files at once. Try again in a moment.",
            ));
        }
        let name = files::safe_name(raw_name);
        let mime = files::mime_for(&name);
        let mut made = None;
        let mut folder_made = false;
        for _ in 0..20 {
            let part = dir.join(format!("{name}.{}.part", random_b64(6)));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&part)
            {
                Ok(f) => {
                    made = Some((f, part));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && !folder_made => {
                    std::fs::create_dir_all(&dir).map_err(|_| CoreError::Storage)?;
                    folder_made = true;
                }
                Err(_) => return Err(CoreError::Storage),
            }
        }
        let (file, part) = made.ok_or(CoreError::Storage)?;
        if shell::free_bytes(&dir) < size.saturating_add(SPACE_RESERVE) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err(CoreError::NoSpace);
        }
        let item = match self.store.insert_file(
            Direction::PhoneToPc,
            &name,
            size,
            mime,
            &part,
            "receiving",
            Some((&device.id, &device.name)),
            now_ms(),
        ) {
            Ok(i) => i,
            Err(e) => {
                tracing::error!("could not save a file item: {e}");
                let _ = std::fs::remove_file(&part);
                return Err(CoreError::Storage);
            }
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let view = TransferView {
            id: item.id,
            device_id: device.id.clone(),
            direction: Direction::PhoneToPc,
            name,
            size,
            done: 0,
            state: "receiving",
            error: None,
        };
        self.transfers_lock().insert(
            item.id,
            Active {
                view: view.clone(),
                cancel: cancel.clone(),
                last_emit: Instant::now(),
            },
        );
        self.emit(Event::Progress(view));
        self.emit(Event::Item(Arc::new(item.clone())));
        self.changed();
        Ok(Upload {
            id: item.id,
            file,
            cancel,
        })
    }

    /// Bytes received so far. Pushes a progress message at most a few times a second.
    pub fn upload_progress(&self, id: u64, done: u64) {
        let view = {
            let mut t = self.transfers_lock();
            let Some(a) = t.get_mut(&id) else { return };
            a.view.done = done.min(a.view.size);
            if a.last_emit.elapsed() < PROGRESS_EVERY {
                return;
            }
            a.last_emit = Instant::now();
            a.view.clone()
        };
        self.update_transfer(&view);
    }

    /// The whole file arrived: give it its real name, without replacing any
    /// file that is already there, and mark it done.
    pub fn finish_upload(&self, id: u64) -> Result<Item, CoreError> {
        let active = self.transfers_lock().remove(&id);
        let fr = Self::storage(self.store.file_ref(id))?.ok_or(CoreError::NotFound)?;
        let len = std::fs::metadata(&fr.path).map(|m| m.len()).unwrap_or(0);
        if active.is_none() || len != fr.size {
            self.drop_receive(&fr, "The upload was incomplete. Send the file again.");
            return Err(CoreError::Conflict(
                "The upload was incomplete. Send the file again.",
            ));
        }
        let dir = self.receive_dir();
        let landed = match files::move_unique(&fr.path, &dir, &fr.name) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::create_dir_all(&dir)
                .and_then(|()| files::move_unique(&fr.path, &dir, &fr.name)),
            other => other,
        };
        let (path, name) = match landed {
            Ok(v) => v,
            Err(e) => {
                tracing::error!("could not move a received file into place: {e}");
                self.drop_receive(&fr, "Could not save the file");
                return Err(CoreError::Storage);
            }
        };
        shell::mark_from_network(&path);
        Self::storage(self.store.finish_file(id, &path, &name, len))?;
        self.emit(Event::Progress(TransferView {
            id,
            device_id: fr.device_id.clone().unwrap_or_default(),
            direction: Direction::PhoneToPc,
            name,
            size: len,
            done: len,
            state: "done",
            error: None,
        }));
        self.changed();
        Self::storage(self.store.get(id))?.ok_or(CoreError::NotFound)
    }

    /// Remove a half-received file and its history row, and say why.
    fn drop_receive(&self, fr: &FileRef, why: &str) {
        let _ = std::fs::remove_file(&fr.path);
        let _ = self.store.delete(&[fr.id]);
        self.emit(Event::Progress(TransferView {
            id: fr.id,
            device_id: fr.device_id.clone().unwrap_or_default(),
            direction: Direction::PhoneToPc,
            name: fr.name.clone(),
            size: fr.size,
            done: 0,
            state: "failed",
            error: Some(why.to_string()),
        }));
        self.changed();
    }

    /// The upload failed or the phone went away: delete the half file.
    pub fn abort_transfer(&self, id: u64, why: &str) {
        let active = self.transfers_lock().remove(&id);
        let Ok(Some(fr)) = self.store.file_ref(id) else {
            return;
        };
        if fr.state == "receiving" {
            self.drop_receive(&fr, why);
        } else if active.is_some() {
            self.changed();
        }
    }

    /// Ask a running transfer to stop. Returns false if none is running.
    pub fn cancel_transfer(&self, id: u64) -> bool {
        match self.transfers_lock().get(&id) {
            Some(a) => {
                a.cancel.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    // ---- PC to phone ----

    /// Offer a file that is already on this PC to some of the paired devices.
    /// This is for code inside the app (the Explorer menu, the drop tray, the
    /// forward action): the page can never name a path.
    pub fn offer_path(&self, path: &Path, targets: &Targets) -> Result<Vec<Item>, CoreError> {
        let items = self.offer_one(path, targets)?;
        self.changed();
        Ok(items)
    }

    pub(super) fn offer_one(&self, path: &Path, targets: &Targets) -> Result<Vec<Item>, CoreError> {
        let meta =
            std::fs::metadata(path)
                .ok()
                .filter(|m| m.is_file())
                .ok_or(CoreError::Conflict(
                    "That file is no longer on this PC. Delete this item from history.",
                ))?;
        let name = files::safe_name(&path.file_name().unwrap_or_default().to_string_lossy());
        let mime = files::mime_for(&name);
        let devices: Vec<Device> = {
            let g = self.lock();
            let mut all: Vec<Device> = g.sessions.values().cloned().collect();
            all.sort_by_key(|d| d.connected_at);
            match targets {
                Targets::All => all,
                Targets::Devices(ids) => all.into_iter().filter(|d| ids.contains(&d.id)).collect(),
            }
        };
        if let Targets::Devices(ids) = targets
            && devices.len() != ids.len()
        {
            return Err(CoreError::NotFound);
        }
        if devices.is_empty() {
            return Err(CoreError::Conflict(
                "No phones yet. Add a phone first, then send again.",
            ));
        }
        let mut items = Vec::new();
        for d in &devices {
            let item = Self::storage(self.store.insert_file(
                Direction::PcToPhone,
                &name,
                meta.len(),
                mime,
                path,
                "offered",
                Some((&d.id, &d.name)),
                now_ms(),
            ))?;
            self.emit(Event::Item(Arc::new(item.clone())));
            items.push(item);
        }
        let label = match (devices.as_slice(), targets) {
            ([one], _) => one.name.clone(),
            (_, Targets::All) => "All phones".to_string(),
            (many, _) => format!("{} phones", many.len()),
        };
        self.expect_delivery(items.iter().map(|i| i.id).collect(), label);
        Ok(items)
    }

    fn expect_delivery(&self, items: Vec<u64>, label: String) {
        let mut g = self.lock();
        g.batches.push(Batch {
            pending: items,
            label,
        });
        let extra = g.batches.len().saturating_sub(MAX_BATCHES);
        g.batches.drain(..extra);
    }

    fn set_send_result(g: &mut Inner, failed: bool, text: String, item: Option<u64>) {
        g.send_result = SendResult {
            id: g.send_result.id + 1,
            failed,
            text,
            item,
        };
    }

    fn item_delivered(&self, id: u64) {
        let said = {
            let mut g = self.lock();
            let Some(pos) = g.batches.iter().position(|b| b.pending.contains(&id)) else {
                return;
            };
            g.batches[pos].pending.retain(|i| *i != id);
            if g.batches[pos].pending.is_empty() {
                let batch = g.batches.remove(pos);
                Self::set_send_result(&mut g, false, format!("Sent to {}", batch.label), None);
                true
            } else {
                false
            }
        };
        if said {
            self.emit(Event::Changed);
        }
    }

    fn fail_send(&self, fr: &FileRef) {
        if fr.state == "failed" {
            return;
        }
        let _ = self.store.set_file_state(fr.id, "failed");
        {
            let mut g = self.lock();
            for b in &mut g.batches {
                b.pending.retain(|i| *i != fr.id);
            }
            g.batches.retain(|b| !b.pending.is_empty());
            Self::set_send_result(
                &mut g,
                true,
                format!("Couldn't send {}", fr.name),
                Some(fr.id),
            );
        }
        self.changed();
    }

    pub fn retry_item(&self, id: u64) -> Result<Item, CoreError> {
        let fr = Self::storage(self.store.file_ref(id))?.ok_or(CoreError::NotFound)?;
        if fr.direction != Direction::PcToPhone || fr.state != "failed" {
            return Err(CoreError::Conflict(
                "Only a send that failed can be tried again. Send the file again from the strip.",
            ));
        }
        if !fr.path.is_file() {
            return Err(CoreError::Conflict(
                "That file is no longer on this PC. Delete this item from history.",
            ));
        }
        let device = {
            let g = self.lock();
            g.sessions
                .values()
                .find(|d| Some(d.id.as_str()) == fr.device_id.as_deref())
                .cloned()
        }
        .ok_or(CoreError::NotFound)?;
        Self::storage(self.store.set_file_state(id, "offered"))?;
        self.expect_delivery(vec![id], device.name.clone());
        let item = Self::storage(self.store.get(id))?.ok_or(CoreError::NotFound)?;
        self.emit(Event::Item(Arc::new(item.clone())));
        self.changed();
        Ok(item)
    }

    pub fn file_exists(&self, id: u64) -> Option<bool> {
        self.file_for(id).map(|fr| fr.path.is_file())
    }

    /// Offer a file already in history (one that was received) to devices.
    pub fn send_file(&self, id: u64, targets: &Targets) -> Result<Vec<Item>, CoreError> {
        let fr = Self::storage(self.store.file_ref(id))?.ok_or(CoreError::NotFound)?;
        if !matches!(fr.state.as_str(), "done" | "shelf") {
            return Err(CoreError::Conflict(
                "That file is not finished yet. Wait for it to finish, then send again.",
            ));
        }
        let items = self.offer_path(&fr.path, targets)?;
        // A file taken off the shelf and sent leaves the shelf (the file itself stays).
        if fr.state == "shelf" {
            let _ = self.store.delete(&[id]);
            self.remove_thumb(id);
            self.changed();
        }
        Ok(items)
    }

    pub fn file_for(&self, id: u64) -> Option<FileRef> {
        self.store.file_ref(id).ok().flatten()
    }

    /// A short-lived address the phone can hand to its browser's downloader.
    /// Only the device the file was offered to can ask for one.
    pub fn create_ticket(&self, device: &Device, id: u64) -> Result<String, CoreError> {
        let fr = Self::storage(self.store.file_ref(id))?.ok_or(CoreError::NotFound)?;
        let mine = fr.direction == Direction::PcToPhone
            && fr.device_id.as_deref() == Some(device.id.as_str());
        if !mine || !matches!(fr.state.as_str(), "offered" | "sending" | "done") {
            return Err(CoreError::NotFound);
        }
        let now = now_ms();
        let token = random_b64(24);
        let mut t = self.tickets.lock().unwrap_or_else(|e| e.into_inner());
        t.retain(|_, v| v.expires > now);
        if t.len() >= MAX_TICKETS {
            return Err(CoreError::TooManyPending);
        }
        t.insert(
            token.clone(),
            Ticket {
                device_id: device.id.clone(),
                item: id,
                expires: now + TICKET_TTL_MS,
            },
        );
        Ok(token)
    }

    /// The file a valid ticket stands for, if the device is still paired and
    /// the file is still on disk. Not consumed: a resumed download reuses it.
    pub fn redeem_ticket(&self, token: &str) -> Option<FileRef> {
        let (device_id, item) = {
            let t = self.tickets.lock().unwrap_or_else(|e| e.into_inner());
            let tk = t.get(token).filter(|tk| tk.expires > now_ms())?;
            (tk.device_id.clone(), tk.item)
        };
        if !self.lock().sessions.values().any(|d| d.id == device_id) {
            return None;
        }
        let fr = self.file_for(item)?;
        if fr.device_id.as_deref() != Some(device_id.as_str()) {
            return None;
        }
        if !fr.path.is_file() {
            self.fail_send(&fr);
            return None;
        }
        Some(fr)
    }

    /// Start counting a download that begins at byte `start`.
    pub fn begin_download(self: &Arc<Self>, fr: &FileRef, start: u64) -> Download {
        let cancel = Arc::new(AtomicBool::new(false));
        let view = TransferView {
            id: fr.id,
            device_id: fr.device_id.clone().unwrap_or_default(),
            direction: Direction::PcToPhone,
            name: fr.name.clone(),
            size: fr.size,
            done: start.min(fr.size),
            state: "sending",
            error: None,
        };
        self.transfers_lock().insert(
            fr.id,
            Active {
                view: view.clone(),
                cancel: cancel.clone(),
                last_emit: Instant::now(),
            },
        );
        let _ = self.store.set_file_state(fr.id, "sending");
        self.emit(Event::Progress(view.clone()));
        self.changed();
        Download {
            core: self.clone(),
            view,
            prior: fr.state.clone(),
            start,
            sent: 0,
            last_emit: Instant::now(),
            cancel,
        }
    }

    // ---- thumbnails ----

    fn thumb_dir(&self) -> PathBuf {
        self.data_dir.join("thumbs")
    }

    /// Make a thumbnail with the Windows Shell and remember it. No network.
    pub fn make_thumb(&self, id: u64) {
        let Some(fr) = self.file_for(id) else { return };
        if fr.state == "receiving" || files::never_has_thumbnail(&fr.name) || !fr.path.is_file() {
            return;
        }
        let _one_at_a_time = self.thumb_gate.lock().unwrap_or_else(|e| e.into_inner());
        let dest = self.thumb_dir().join(format!("{id}.png"));
        if shell::thumbnail(&fr.path, &dest) && self.store.set_thumb(id, &dest).is_ok() {
            self.changed();
        }
    }

    pub fn thumb_file(&self, id: u64) -> Option<PathBuf> {
        self.file_for(id)?.thumb.filter(|p| p.is_file())
    }

    pub(super) fn remove_thumb(&self, id: u64) {
        let _ = std::fs::remove_file(self.thumb_dir().join(format!("{id}.png")));
    }

    /// Delete cached thumbnails whose item is gone.
    pub(super) fn sweep_thumbs(&self) {
        let Ok(live) = self.store.all_ids() else {
            return;
        };
        let Ok(rd) = std::fs::read_dir(self.thumb_dir()) else {
            return;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            let id = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse::<u64>().ok());
            if path.extension().is_some_and(|e| e == "png")
                && id.is_some_and(|i| !live.contains(&i))
            {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}
