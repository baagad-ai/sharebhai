//! Sending files that are already on this PC: dropped on the island, or chosen
//! in Explorer's right-click menu. Files only; a folder is refused.

use std::path::Path;

use super::facts::PickFacts;
use super::*;
use crate::files;
use crate::menu::SendTarget;

/// What a send did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SendOutcome {
    /// Files offered to phones.
    pub offered: usize,
    /// Files kept on the shelf.
    pub shelved: usize,
    /// Folders, missing files and the like that were skipped.
    pub refused: usize,
    /// History items made (one per file and device), for thumbnails.
    pub items: Vec<u64>,
    pub problem: Option<String>,
}

#[derive(Default)]
pub struct Pick {
    paths: Vec<PathBuf>,
    files: usize,
    name: String,
    errors: HashMap<String, String>,
}

fn files_phrase(names: &[String]) -> String {
    match names {
        [one] => one.clone(),
        many => format!("{} files", many.len()),
    }
}

/// The one quiet line shown after a send.
pub fn notice_text(names: &[String], to: Option<&str>, refused: usize) -> String {
    let main = match (names.is_empty(), to) {
        (true, _) => "Folders are skipped. Only files can be sent.".to_string(),
        (false, Some(to)) => format!("Sending {} to {to}", files_phrase(names)),
        (false, None) => format!("Kept {} on the shelf", files_phrase(names)),
    };
    if refused > 0 && !names.is_empty() {
        format!("{main}. Folders were skipped.")
    } else {
        main
    }
}

impl Core {
    /// Paired devices as (id, name), oldest first. The Explorer menu lists them.
    pub fn devices_list(&self) -> Vec<(String, String)> {
        let g = self.lock();
        let mut v: Vec<&Device> = g.sessions.values().collect();
        v.sort_by_key(|d| d.connected_at);
        v.iter().map(|d| (d.id.clone(), d.name.clone())).collect()
    }

    /// A short line for the island to peek at. Each one gets a new number.
    pub fn set_notice(&self, text: &str) {
        {
            let mut g = self.lock();
            g.notice.0 += 1;
            g.notice.1 = text.to_string();
        }
        self.emit(Event::Changed);
    }

    /// Keep a file on the shelf. It stays where it is: the shelf only remembers
    /// the path, it never copies.
    pub fn shelve_path(&self, path: &Path) -> Result<Item, CoreError> {
        let item = self.shelve_one(path)?;
        self.changed();
        Ok(item)
    }

    fn shelve_one(&self, path: &Path) -> Result<Item, CoreError> {
        let meta =
            std::fs::metadata(path)
                .ok()
                .filter(|m| m.is_file())
                .ok_or(CoreError::Conflict(
                    "That is not a file. Choose a single file.",
                ))?;
        let name = files::safe_name(&path.file_name().unwrap_or_default().to_string_lossy());
        let item = Self::storage(self.store.insert_file(
            Direction::PcToPhone,
            &name,
            meta.len(),
            files::mime_for(&name),
            path,
            "shelf",
            None,
            now_ms(),
        ))?;
        Ok(item)
    }

    pub fn begin_pick(&self, paths: Vec<PathBuf>) {
        let files: Vec<&PathBuf> = paths.iter().filter(|p| p.is_file()).collect();
        let Some(first) = files.first() else {
            self.set_notice(&notice_text(&[], None, paths.len()));
            self.clear_pick();
            return;
        };
        let pick = Pick {
            name: files::safe_name(&first.file_name().unwrap_or_default().to_string_lossy()),
            files: files.len(),
            paths,
            errors: HashMap::new(),
        };
        *self.pick.lock().unwrap_or_else(|e| e.into_inner()) = pick;
        self.emit(Event::Changed);
    }

    fn clear_pick(&self) {
        let had = !std::mem::take(&mut *self.pick.lock().unwrap_or_else(|e| e.into_inner()))
            .paths
            .is_empty();
        if had {
            self.emit(Event::Changed);
        }
    }

    pub fn pick_facts(&self) -> Option<PickFacts> {
        let pick = self.pick.lock().unwrap_or_else(|e| e.into_inner());
        if pick.paths.is_empty() {
            return None;
        }
        Some(PickFacts {
            count: pick.files,
            name: pick.name.clone(),
            folders: pick.paths.len() - pick.files,
            errors: (!pick.errors.is_empty()).then(|| pick.errors.clone()),
        })
    }

    pub fn finish_pick(&self, target: Option<&SendTarget>) -> Option<SendOutcome> {
        let (paths, name) = {
            let pick = self.pick.lock().unwrap_or_else(|e| e.into_inner());
            if pick.paths.is_empty() {
                return None;
            }
            (pick.paths.clone(), pick.name.clone())
        };
        let Some(target) = target else {
            self.clear_pick();
            self.emit(Event::Changed);
            return Some(SendOutcome::default());
        };
        let mut out = self.send_paths_inner(target, &paths, false);
        let failed = out.offered + out.shelved == 0;
        if failed {
            let why = out.problem.take().unwrap_or_else(|| {
                let verb = if matches!(target, SendTarget::Shelf) {
                    "keep"
                } else {
                    "send"
                };
                format!("Could not {verb} {name}. The file is no longer there.")
            });
            self.pick
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .errors
                .insert(target.arg().to_string(), why.clone());
            out.problem = Some(why);
            self.emit(Event::Changed);
        } else {
            self.clear_pick();
        }
        Some(out)
    }

    /// Offer or shelve files. Sets the notice the island shows. A device that
    /// is not connected just waits for the phone to open sharebhai.
    pub fn send_paths(&self, target: &SendTarget, paths: &[PathBuf]) -> SendOutcome {
        self.send_paths_inner(target, paths, true)
    }

    fn send_paths_inner(
        &self,
        target: &SendTarget,
        paths: &[PathBuf],
        notify: bool,
    ) -> SendOutcome {
        let mut out = SendOutcome::default();
        let files: Vec<&PathBuf> = paths.iter().filter(|p| p.is_file()).collect();
        out.refused = paths.len() - files.len();
        let names: Vec<String> = files
            .iter()
            .map(|p| files::safe_name(&p.file_name().unwrap_or_default().to_string_lossy()))
            .collect();
        let devices = self.devices_list();
        let to: Option<String> = match target {
            SendTarget::Shelf => None,
            SendTarget::All => Some(match devices.as_slice() {
                [(_, one)] => one.clone(),
                _ => "All phones".to_string(),
            }),
            SendTarget::Device(id) => match devices.iter().find(|(d, _)| d == id) {
                Some((_, name)) => Some(name.clone()),
                None => {
                    let why = "That phone is no longer paired. Pair it again, then send again.";
                    if notify {
                        self.set_notice(why);
                    }
                    out.problem = Some(why.to_string());
                    out.refused = paths.len();
                    return out;
                }
            },
        };
        if matches!(target, SendTarget::All) && devices.is_empty() {
            let why = "No phones yet. Add a phone first, then send again.";
            if notify {
                self.set_notice(why);
            }
            out.problem = Some(why.to_string());
            out.refused = paths.len();
            return out;
        }
        let targets = match target {
            SendTarget::All => Targets::All,
            SendTarget::Device(id) => Targets::Devices(vec![id.clone()]),
            SendTarget::Shelf => Targets::Devices(vec![]),
        };
        let mut done = Vec::new();
        for (path, name) in files.iter().zip(&names) {
            let result = match target {
                SendTarget::Shelf => self.shelve_one(path).map(|i| vec![i]),
                _ => self.offer_one(path, &targets),
            };
            match result {
                Ok(items) => {
                    out.items.extend(items.iter().map(|i| i.id));
                    done.push(name.clone());
                }
                Err(_) => out.refused += 1,
            }
        }
        if !done.is_empty() {
            self.changed();
        }
        match target {
            SendTarget::Shelf => out.shelved = done.len(),
            _ => out.offered = done.len(),
        }
        if notify || !done.is_empty() {
            self.set_notice(&notice_text(&done, to.as_deref(), out.refused));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_says_what_happened_in_a_few_words() {
        let one = vec!["IMG_1.jpg".to_string()];
        let three: Vec<String> = (1..=3).map(|i| format!("f{i}")).collect();
        assert_eq!(
            notice_text(&three, Some("Pixel 8"), 0),
            "Sending 3 files to Pixel 8"
        );
        assert_eq!(
            notice_text(&one, Some("All phones"), 0),
            "Sending IMG_1.jpg to All phones"
        );
        assert_eq!(notice_text(&three, None, 0), "Kept 3 files on the shelf");
        assert_eq!(notice_text(&one, None, 0), "Kept IMG_1.jpg on the shelf");
        assert_eq!(
            notice_text(&[], Some("Pixel 8"), 2),
            "Folders are skipped. Only files can be sent."
        );
        assert_eq!(
            notice_text(&one, Some("Pixel 8"), 1),
            "Sending IMG_1.jpg to Pixel 8. Folders were skipped."
        );
    }
}
