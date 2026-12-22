use std::path::{Path, PathBuf};

use phone_share::core::Core;
use phone_share::elevate::Outcome;
use phone_share::menu::SendTarget;

use super::intent::CoreCall;

pub trait Effects {
    fn write_clipboard(&self, text: &str) -> Result<(), String>;
    fn open(&self, path: &Path) -> bool;
    fn reveal(&self, path: &Path) -> bool;
    fn pick_folder(&self, start: &Path) -> Option<PathBuf>;
    fn make_private(&self) -> Outcome;
}

pub struct System;

impl Effects for System {
    fn write_clipboard(&self, text: &str) -> Result<(), String> {
        phone_share::clipboard::write_text(text)
    }

    fn open(&self, path: &Path) -> bool {
        phone_share::shell::open(path)
    }

    fn reveal(&self, path: &Path) -> bool {
        phone_share::shell::reveal(path)
    }

    fn pick_folder(&self, start: &Path) -> Option<PathBuf> {
        phone_share::shell::pick_folder(start).ok().flatten()
    }

    fn make_private(&self) -> Outcome {
        phone_share::elevate::make_this_network_private()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Nothing,
    ReopenNetwork,
    ShareAnyway,
    TextSent,
}

const GONE: &str = "The file is no longer on this PC. Delete this item from history, or ask the phone to send it again.";

fn on_disk(core: &Core, id: u64) -> Option<phone_share::store::FileRef> {
    let file = core.file_for(id).filter(|f| f.path.is_file());
    if file.is_none() {
        core.set_notice(GONE);
    }
    file
}

pub fn perform(core: &Core, call: &CoreCall, fx: &dyn Effects) -> After {
    match call {
        CoreCall::Approve(id) => {
            if let Err(e) = core.approve(id) {
                tracing::warn!("approve failed: {e:?}");
            }
        }
        CoreCall::Deny(id) => {
            if let Err(e) = core.deny(id) {
                tracing::warn!("deny failed: {e:?}");
            }
        }
        CoreCall::CancelTransfer(id) => {
            core.cancel_transfer(*id);
        }
        CoreCall::Copy(id) => {
            let text = core
                .history()
                .into_iter()
                .find(|i| i.id == *id && i.file.is_none())
                .map(|i| i.text);
            if let Some(text) = text {
                core.mark_clipboard_write(&text);
                if let Err(e) = fx.write_clipboard(&text) {
                    tracing::warn!("could not write the PC clipboard: {e}");
                    core.set_notice("Could not copy to the clipboard");
                }
            }
        }
        CoreCall::Open(id) => {
            if let Some(file) = on_disk(core, *id) {
                let done = if phone_share::files::runs_code(&file.name) {
                    fx.reveal(&file.path)
                } else {
                    fx.open(&file.path)
                };
                if !done {
                    core.set_notice("Windows could not open the file. Open it from File Explorer.");
                }
            }
        }
        CoreCall::Reveal(id) => {
            if let Some(file) = on_disk(core, *id)
                && !fx.reveal(&file.path)
            {
                core.set_notice("Windows could not open the folder. Open it from File Explorer.");
            }
        }
        CoreCall::Retry(id) => {
            if let Err(e) = core.retry_item(*id) {
                tracing::warn!("retry failed: {e:?}");
                core.set_notice("Could not send that again. Send the file again from the phone.");
            }
        }
        CoreCall::Choose(target) => {
            if let Some(t) = SendTarget::parse(target)
                && let Some(out) = core.finish_pick(Some(&t))
            {
                for id in out.items {
                    core.make_thumb(id);
                }
            }
        }
        CoreCall::CancelPick => {
            core.finish_pick(None);
        }
        CoreCall::ChangeFolder => {
            if let Some(dir) = fx.pick_folder(&core.receive_dir())
                && let Err(e) = core.set_receive_dir(&dir.to_string_lossy())
            {
                tracing::warn!("receive folder refused: {e:?}");
                core.set_notice("That folder cannot be used. Pick another one.");
            }
        }
        CoreCall::ShareAnyway => return After::ShareAnyway,
        CoreCall::Delete(id) => {
            if let Err(e) = core.delete_items(&[*id]) {
                tracing::warn!("delete failed: {e:?}");
                core.set_notice("Could not remove that item.");
            }
        }
        CoreCall::SendText(text) => match core.pc_text(text.clone()) {
            Ok(_) => return After::TextSent,
            Err(e) => {
                tracing::warn!("send text failed: {e:?}");
                core.set_notice("Could not send that text. Try again.");
            }
        },
        CoreCall::FixNetwork => {
            if fx.make_private() == Outcome::Done {
                return After::ReopenNetwork;
            }
        }
    }
    After::Nothing
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{temp_dir, test_core};
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake {
        clipboard: RefCell<Vec<String>>,
        opened: RefCell<Vec<PathBuf>>,
        revealed: RefCell<Vec<PathBuf>>,
        folder: RefCell<Option<PathBuf>>,
        private: RefCell<Option<Outcome>>,
    }

    impl Effects for Fake {
        fn write_clipboard(&self, text: &str) -> Result<(), String> {
            self.clipboard.borrow_mut().push(text.to_string());
            Ok(())
        }
        fn open(&self, path: &Path) -> bool {
            self.opened.borrow_mut().push(path.to_path_buf());
            true
        }
        fn reveal(&self, path: &Path) -> bool {
            self.revealed.borrow_mut().push(path.to_path_buf());
            true
        }
        fn pick_folder(&self, _start: &Path) -> Option<PathBuf> {
            self.folder.borrow().clone()
        }
        fn make_private(&self) -> Outcome {
            self.private.borrow().unwrap_or(Outcome::Failed)
        }
    }

    fn token(c: &Core) -> String {
        c.pair_url().split("#t=").nth(1).unwrap().to_string()
    }

    fn paired(name: &str) -> (Core, phone_share::core::Device) {
        let core = test_core(name);
        let (id, _) = core.pair(&token(&core), "Pixel 8").unwrap();
        let device = core.approve(&id).unwrap();
        (core, device)
    }

    fn shelved_file(core: &Core, name: &str) -> u64 {
        let file = temp_dir("action-file").join(name);
        std::fs::write(&file, b"hello").unwrap();
        let out = core.send_paths(&SendTarget::Shelf, std::slice::from_ref(&file));
        out.items[0]
    }

    #[test]
    fn copy_writes_the_text_and_is_not_echoed_to_the_phones() {
        let (core, device) = paired("act-copy");
        core.update_settings(phone_share::core::SettingsUpdate {
            pc_clipboard_push: Some(true),
            ..Default::default()
        });
        let (alpha, _) = core.phone_text(&device, "alpha".into()).unwrap();
        core.phone_text(&device, "beta".into()).unwrap();
        assert!(core.on_pc_clipboard("gamma".into()).is_some());
        let fx = Fake::default();
        perform(&core, &CoreCall::Copy(alpha.id), &fx);
        assert_eq!(*fx.clipboard.borrow(), vec!["alpha".to_string()]);
        assert!(core.on_pc_clipboard("alpha".into()).is_none());
    }

    #[test]
    fn copy_of_a_file_item_writes_nothing() {
        let (core, _) = paired("act-copy-file");
        let id = shelved_file(&core, "a.txt");
        let fx = Fake::default();
        perform(&core, &CoreCall::Copy(id), &fx);
        assert!(fx.clipboard.borrow().is_empty());
    }

    #[test]
    fn open_opens_a_plain_file_and_shows_a_program_in_its_folder() {
        let (core, _) = paired("act-open");
        let (note, program) = (
            shelved_file(&core, "a.txt"),
            shelved_file(&core, "setup.exe"),
        );
        let fx = Fake::default();
        perform(&core, &CoreCall::Open(note), &fx);
        perform(&core, &CoreCall::Open(program), &fx);
        assert_eq!(fx.opened.borrow().len(), 1);
        assert!(fx.opened.borrow()[0].ends_with("a.txt"));
        assert_eq!(fx.revealed.borrow().len(), 1);
        assert!(fx.revealed.borrow()[0].ends_with("setup.exe"));
    }

    #[test]
    fn show_in_folder_reveals_the_file() {
        let (core, _) = paired("act-reveal");
        let id = shelved_file(&core, "a.txt");
        let fx = Fake::default();
        perform(&core, &CoreCall::Reveal(id), &fx);
        assert_eq!(fx.revealed.borrow().len(), 1);
    }

    #[test]
    fn a_file_that_vanished_says_so_instead_of_opening() {
        let (core, _) = paired("act-gone");
        let id = shelved_file(&core, "a.txt");
        let path = core.file_for(id).unwrap().path;
        std::fs::remove_file(path).unwrap();
        let fx = Fake::default();
        perform(&core, &CoreCall::Open(id), &fx);
        assert!(fx.opened.borrow().is_empty());
        assert_eq!(core.island_facts().notice.text, GONE);
    }

    #[test]
    fn retry_of_an_unknown_item_says_so() {
        let (core, _) = paired("act-retry");
        perform(&core, &CoreCall::Retry(9999), &Fake::default());
        assert!(!core.island_facts().notice.text.is_empty());
    }

    #[test]
    fn change_folder_sets_the_receive_folder_the_picker_returned() {
        let core = test_core("act-folder");
        let dir = temp_dir("act-folder-dir");
        let fx = Fake::default();
        *fx.folder.borrow_mut() = Some(dir.clone());
        perform(&core, &CoreCall::ChangeFolder, &fx);
        assert_eq!(core.receive_dir(), dir);
    }

    #[test]
    fn a_cancelled_folder_picker_changes_nothing() {
        let core = test_core("act-folder-cancel");
        let before = core.receive_dir();
        perform(&core, &CoreCall::ChangeFolder, &Fake::default());
        assert_eq!(core.receive_dir(), before);
    }

    #[test]
    fn fix_network_asks_to_reopen_only_after_the_network_turned_private() {
        let core = test_core("act-net");
        let fx = Fake::default();
        assert_eq!(perform(&core, &CoreCall::FixNetwork, &fx), After::Nothing);
        *fx.private.borrow_mut() = Some(Outcome::Declined);
        assert_eq!(perform(&core, &CoreCall::FixNetwork, &fx), After::Nothing);
        *fx.private.borrow_mut() = Some(Outcome::Done);
        assert_eq!(
            perform(&core, &CoreCall::FixNetwork, &fx),
            After::ReopenNetwork
        );
    }

    #[test]
    fn delete_takes_the_item_off_the_shelf_and_leaves_the_file() {
        let (core, _) = paired("act-delete");
        let id = shelved_file(&core, "a.txt");
        let path = core.file_for(id).unwrap().path;
        perform(&core, &CoreCall::Delete(id), &Fake::default());
        assert!(core.history().iter().all(|i| i.id != id));
        assert!(path.is_file());
    }

    #[test]
    fn send_text_adds_a_pc_item_and_reports_it_sent() {
        let (core, _) = paired("act-text");
        let after = perform(&core, &CoreCall::SendText("hello".into()), &Fake::default());
        assert_eq!(after, After::TextSent);
        assert!(core.history().iter().any(|i| i.text == "hello"));
    }

    #[test]
    fn send_text_that_is_refused_says_so_and_keeps_the_draft() {
        let (core, _) = paired("act-text-empty");
        let after = perform(&core, &CoreCall::SendText(String::new()), &Fake::default());
        assert_eq!(after, After::Nothing);
        assert!(!core.island_facts().notice.text.is_empty());
    }

    #[test]
    fn share_anyway_asks_to_reopen_the_network_for_public() {
        let core = test_core("act-share");
        assert_eq!(
            perform(&core, &CoreCall::ShareAnyway, &Fake::default()),
            After::ShareAnyway
        );
    }

    #[test]
    fn choose_sends_the_waiting_files_and_cancel_clears_them() {
        let (core, _) = paired("act-pick");
        let file = temp_dir("act-pick-file").join("p.txt");
        std::fs::write(&file, b"x").unwrap();
        core.begin_pick(vec![file.clone()]);
        assert!(core.island_facts().pick.is_some());
        perform(&core, &CoreCall::Choose("shelf".into()), &Fake::default());
        assert!(core.island_facts().pick.is_none());
        assert_eq!(core.history().len(), 1);
        core.begin_pick(vec![file]);
        perform(&core, &CoreCall::CancelPick, &Fake::default());
        assert!(core.island_facts().pick.is_none());
        assert_eq!(core.history().len(), 1);
    }

    #[test]
    fn allow_and_deny_answer_a_pairing_request() {
        let core = test_core("act-pair");
        let (a, _) = core.pair(&token(&core), "Pixel").unwrap();
        let (b, _) = core.pair(&token(&core), "Galaxy").unwrap();
        perform(&core, &CoreCall::Approve(a), &Fake::default());
        perform(&core, &CoreCall::Deny(b), &Fake::default());
        let facts = core.island_facts();
        assert!(facts.pending.is_empty());
        assert_eq!(facts.devices.len(), 1);
    }
}
