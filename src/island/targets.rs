use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sharebhai_island_model::{
    ActionId, BhaiState, ButtonVariant, ButtonView, DraggedChip, DropView, IconName, PickView,
    TargetTone, TargetView,
};

use super::bhai::{BhaiEnergy, apply_energy};
use super::input::{Device, PickState};
use super::peek::middle_ellipsis;

pub const DROP_HINT: &str = "Esc cancels";
pub const PICK_HINT: &str = "Arrow keys move · Enter sends";
pub const PICK_NAME_MAX: usize = 44;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropTarget {
    pub id: String,
    pub title: String,
    pub line: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct TargetLook {
    pub icon: IconName,
    pub tone: TargetTone,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DraggedFiles {
    pub name: String,
    pub more: f64,
}

pub fn drop_targets(devices: &[Device]) -> Vec<DropTarget> {
    let mut targets = Vec::new();
    if devices.len() > 1 {
        targets.push(DropTarget {
            id: "all".into(),
            title: "All phones".into(),
            line: format!("{} phones", devices.len()),
        });
    }
    targets.extend(devices.iter().map(|d| DropTarget {
        id: d.id.clone(),
        title: d.name.clone(),
        line: if d.connected {
            "Ready".into()
        } else {
            "Waits until it opens sharebhai".into()
        },
    }));
    targets.push(DropTarget {
        id: "shelf".into(),
        title: "Keep on shelf".into(),
        line: "Choose later".into(),
    });
    targets
}

pub fn pick_targets(devices: &[Device]) -> Vec<DropTarget> {
    let mut targets = drop_targets(devices);
    if devices.is_empty() {
        targets.insert(
            0,
            DropTarget {
                id: "add".into(),
                title: "Add a phone".into(),
                line: "No phone is paired yet".into(),
            },
        );
    }
    targets
}

pub fn pick_heading(count: u32, name: &str) -> String {
    if count == 1 {
        format!("Send {name} to")
    } else {
        format!("Send {count} files to")
    }
}

pub fn target_look(id: &str, devices: &[Device]) -> TargetLook {
    let (icon, tone) = match id {
        "all" => (IconName::Phones, TargetTone::Default),
        "shelf" => (IconName::Shelf, TargetTone::Default),
        "add" => (IconName::Plus, TargetTone::Add),
        _ => {
            let away = devices
                .iter()
                .find(|d| d.id == id)
                .is_some_and(|d| !d.connected);
            (
                IconName::Phone,
                if away {
                    TargetTone::Away
                } else {
                    TargetTone::Default
                },
            )
        }
    };
    TargetLook { icon, tone }
}

pub fn first_hot(targets: &[DropTarget], devices: &[Device]) -> String {
    devices
        .iter()
        .find(|d| d.connected && targets.iter().any(|t| t.id == d.id))
        .map(|d| d.id.clone())
        .unwrap_or_else(|| targets[0].id.clone())
}

pub fn pick_errors(
    errors: Option<&BTreeMap<String, String>>,
    targets: &[DropTarget],
) -> Vec<String> {
    let Some(errors) = errors else {
        return Vec::new();
    };
    let ids: BTreeSet<&str> = targets.iter().map(|t| t.id.as_str()).collect();
    let known = targets
        .iter()
        .filter_map(|t| errors.get(&t.id))
        .filter(|l| !l.is_empty());
    let other = errors
        .iter()
        .filter(|(id, _)| !ids.contains(id.as_str()))
        .map(|(_, line)| line);
    let mut lines: Vec<String> = Vec::new();
    for line in known.chain(other) {
        if !lines.contains(line) {
            lines.push(line.clone());
        }
    }
    lines
}

pub fn dragged_label(files: Option<&DraggedFiles>) -> Option<DraggedChip> {
    let files = files.filter(|f| !f.name.is_empty())?;
    Some(DraggedChip {
        name: files.name.clone(),
        more: files.more.floor().max(0.0) as u32,
    })
}

fn target_views(list: &[DropTarget], devices: &[Device]) -> Vec<TargetView> {
    list.iter()
        .map(|t| {
            let look = target_look(&t.id, devices);
            TargetView {
                id: t.id.clone(),
                title: t.title.clone(),
                sub: t.line.clone(),
                icon: look.icon,
                tone: look.tone,
            }
        })
        .collect()
}

pub struct Look {
    pub show_bhai: bool,
    pub energy: BhaiEnergy,
    pub reduced_motion: bool,
}

fn face(state: BhaiState, look: &Look) -> Option<BhaiState> {
    look.show_bhai
        .then(|| apply_energy(state, look.energy, look.reduced_motion))
}

pub fn drop_view(
    devices: &[Device],
    hot: Option<&str>,
    files: Option<&DraggedFiles>,
    look: &Look,
) -> DropView {
    DropView {
        face: face(BhaiState::Glance, look),
        title: "Drop to send".into(),
        chip: dragged_label(files),
        hint: DROP_HINT.into(),
        targets: target_views(&drop_targets(devices), devices),
        hot: hot.map(str::to_string),
    }
}

pub fn pick_view(
    pick: &PickState,
    devices: &[Device],
    failure: Option<&str>,
    busy: bool,
    look: &Look,
) -> PickView {
    let list = pick_targets(devices);
    let mut errors = pick_errors(pick.errors.as_ref(), &list);
    if let Some(failure) = failure.filter(|f| !f.is_empty())
        && !errors.iter().any(|e| e == failure)
    {
        errors.push(failure.to_string());
    }
    let skipped = match pick.folders {
        0 => None,
        1 => Some("1 folder skipped. Only files can be sent.".to_string()),
        n => Some(format!("{n} folders skipped. Only files can be sent.")),
    };
    let state = if devices.is_empty() {
        BhaiState::Sleepy
    } else {
        BhaiState::Glance
    };
    PickView {
        face: face(state, look),
        heading: pick_heading(pick.count, &pick.name),
        shown_heading: pick_heading(pick.count, &middle_ellipsis(&pick.name, PICK_NAME_MAX)),
        skipped,
        cancel: ButtonView {
            action: ActionId::CancelPick,
            label: "Cancel · Esc".into(),
            icon: None,
            variant: ButtonVariant::Quiet,
            disabled: false,
        },
        hot: Some(first_hot(&list, devices)),
        targets: target_views(&list, devices),
        busy,
        errors,
        hint: PICK_HINT.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};

    fn picked(devices: &[Device]) -> Vec<DropTarget> {
        pick_targets(devices)
    }

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/targets.json"),
            |f, a| match f {
                "dropTargets" => out(drop_targets(&arg::<Vec<Device>>(a, 0))),
                "pickTargets" => out(pick_targets(&arg::<Vec<Device>>(a, 0))),
                "pickHeading" => out(pick_heading(arg(a, 0), &arg::<String>(a, 1))),
                "targetLook" => out(target_look(&arg::<String>(a, 0), &arg::<Vec<Device>>(a, 1))),
                "firstHotPick" => {
                    let devices = arg::<Vec<Device>>(a, 0);
                    out(first_hot(&picked(&devices), &devices))
                }
                "pickErrorsFor" => {
                    let errors: Option<BTreeMap<String, String>> = arg(a, 0);
                    let devices = arg::<Vec<Device>>(a, 1);
                    out(pick_errors(errors.as_ref(), &picked(&devices)))
                }
                "draggedLabel" => {
                    let files: Option<DraggedFiles> = arg(a, 0);
                    out(dragged_label(files.as_ref()))
                }
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 29);
    }

    fn device(id: &str, name: &str, connected: bool) -> Device {
        Device {
            id: id.into(),
            name: name.into(),
            connected,
            ..Device::default()
        }
    }

    fn look() -> Look {
        Look {
            show_bhai: true,
            energy: BhaiEnergy::Lively,
            reduced_motion: false,
        }
    }

    #[test]
    fn the_drop_view_names_the_dragged_file_and_targets() {
        let devices = [device("d1", "Pixel 8", true), device("d2", "iPhone", false)];
        let files = DraggedFiles {
            name: "report.pdf".into(),
            more: 2.0,
        };
        let v = drop_view(&devices, Some("d1"), Some(&files), &look());
        assert_eq!(v.title, "Drop to send");
        assert_eq!(v.face, Some(BhaiState::Glance));
        assert_eq!(
            v.chip,
            Some(DraggedChip {
                name: "report.pdf".into(),
                more: 2
            })
        );
        assert_eq!(v.hot.as_deref(), Some("d1"));
        let ids: Vec<&str> = v.targets.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["all", "d1", "d2", "shelf"]);
        assert_eq!(v.targets[2].tone, TargetTone::Away);
    }

    #[test]
    fn the_drop_view_has_no_face_when_bhai_is_off() {
        let off = Look {
            show_bhai: false,
            ..look()
        };
        assert_eq!(drop_view(&[], None, None, &off).face, None);
    }

    #[test]
    fn the_pick_view_counts_folders_and_picks_the_first_phone_that_is_here() {
        let devices = [device("d1", "Pixel 8", true), device("d2", "iPhone", false)];
        let pick = PickState {
            count: 3,
            name: "report.pdf".into(),
            folders: 1,
            errors: None,
        };
        let v = pick_view(&pick, &devices, None, false, &look());
        assert_eq!(v.heading, "Send 3 files to");
        assert_eq!(
            v.skipped.as_deref(),
            Some("1 folder skipped. Only files can be sent.")
        );
        assert_eq!(v.hot.as_deref(), Some("d1"));
        assert_eq!(v.cancel.label, "Cancel · Esc");
        assert_eq!(v.cancel.action, ActionId::CancelPick);
        assert_eq!(v.hint, "Arrow keys move · Enter sends");
    }

    #[test]
    fn the_pick_view_with_no_phone_sleeps_and_offers_add_first() {
        let pick = PickState {
            count: 1,
            name: "report.pdf".into(),
            folders: 0,
            errors: Some(BTreeMap::from([(
                "shelf".to_string(),
                "Could not keep report.pdf. The file is no longer there.".to_string(),
            )])),
        };
        let v = pick_view(&pick, &[], None, false, &look());
        assert_eq!(v.face, Some(BhaiState::Sleepy));
        assert_eq!(v.targets[0].id, "add");
        assert_eq!(v.hot.as_deref(), Some("add"));
        assert_eq!(v.errors.len(), 1);
        assert_eq!(v.skipped, None);
    }

    #[test]
    fn a_long_name_is_shortened_in_the_shown_heading_only() {
        let name = format!("{}.jpg", "long".repeat(30));
        let pick = PickState {
            count: 1,
            name: name.clone(),
            folders: 0,
            errors: None,
        };
        let v = pick_view(&pick, &[], None, false, &look());
        assert_eq!(v.heading, format!("Send {name} to"));
        assert!(v.shown_heading.contains('…'));
        assert!(v.shown_heading.len() < v.heading.len());
    }

    #[test]
    fn a_send_failure_is_appended_once() {
        let pick = PickState {
            count: 1,
            name: "a".into(),
            folders: 0,
            errors: Some(BTreeMap::from([("d1".to_string(), "same".to_string())])),
        };
        let devices = [device("d1", "Pixel 8", true)];
        let v = pick_view(&pick, &devices, Some("same"), true, &look());
        assert_eq!(v.errors, ["same"]);
        assert!(v.busy);
        let v = pick_view(&pick, &devices, Some("other"), false, &look());
        assert_eq!(v.errors, ["same", "other"]);
    }
}
