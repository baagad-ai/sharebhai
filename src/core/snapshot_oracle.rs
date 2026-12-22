use std::path::PathBuf;

use super::*;

impl Core {
    fn legacy_snapshot(&self) -> serde_json::Value {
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
        let overview = self.store.overview(
            MAX_FEED,
            local_midnight_ms(now, crate::shell::utc_offset_minutes()),
        );
        let boards: Vec<serde_json::Value> = overview
            .boards
            .iter()
            .map(|(name, count)| serde_json::json!({ "name": name, "count": count }))
            .collect();
        serde_json::json!({
            "lanUrl": self.shown_lan_url(),
            "pairUrl": self.pair_url(),
            "pairingExpiresAt": expires,
            "pending": pending,
            "devices": devices,
            "feed": overview.feed.value,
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
            "todayCount": overview.today,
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
            "pick": serde_json::to_value(self.pick_facts()).unwrap(),
            "receiveDir": self.receive_dir().to_string_lossy(),
            "transfers": self.active_transfers(),
            "historyRev": rev,
            "historyCounts": overview.counts,
            "boards": boards,
            "privateSkippedAt": private_skip,
            "httpsUrl": self.https_url(),
            "serverWarnings": self.warnings(),
        })
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "sharebhai-oracle-{name}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub(crate) fn loaded_core(name: &str) -> (Core, PathBuf) {
    let dir = temp_dir(name);
    let core = Core::new(
        Config {
            clipboard: false,
            receive_dir: Some(dir.join("received")),
            store_path: Some(dir.join("history.db")),
            ..Config::default()
        },
        8787,
        None,
    );
    (core, dir)
}

fn token(c: &Core) -> String {
    c.pair_url().split("#t=").nth(1).unwrap().to_string()
}

pub(crate) fn load(c: &Core, dir: &std::path::Path) -> Device {
    let (id, _) = c.pair(&token(c), "Pixel 8").unwrap();
    let pixel = c.approve(&id).unwrap();
    let (id, _) = c.pair(&token(c), "iPhone").unwrap();
    let iphone = c.approve(&id).unwrap();
    c.note_origin(&iphone.id, Some("https://192.168.1.2:8443"));
    c.pair(&token(c), "Galaxy").unwrap();
    c.phone_text(&pixel, "Meet at the east gate at 6.".into())
        .unwrap();
    c.phone_text(&pixel, "https://example.com/a?b=1".into())
        .unwrap();
    c.phone_text(&iphone, "Second phone".into()).unwrap();
    let shelved = dir.join("shelf.txt");
    std::fs::write(&shelved, "kept").unwrap();
    c.shelve_path(&shelved).unwrap();
    c.begin_upload(&pixel, "report.pdf", 5_000_000).unwrap();
    let up = c.begin_upload(&iphone, "photo.jpg", 2_000).unwrap();
    c.upload_progress(up.id, 1_000);
    c.set_notice("Sending report.pdf to Pixel 8");
    c.set_lan(true, true, None);
    c.begin_pick(vec![shelved.clone(), dir.to_path_buf()]);
    pixel
}

#[test]
fn the_snapshot_json_is_the_same_text_as_the_frozen_original_on_a_loaded_core() {
    let (c, dir) = loaded_core("loaded");
    load(&c, &dir);
    let now = c.snapshot();
    let before = c.legacy_snapshot();
    assert_eq!(
        serde_json::to_string(&now).unwrap(),
        serde_json::to_string(&before).unwrap()
    );
    assert_eq!(now["pending"].as_array().unwrap().len(), 1);
    assert_eq!(now["devices"].as_array().unwrap().len(), 2);
    assert_eq!(now["transfers"].as_array().unwrap().len(), 2);
    assert_eq!(
        now["pick"],
        serde_json::json!({"count": 1, "name": "shelf.txt", "folders": 1})
    );
    assert_eq!(now["notice"]["id"], 1);
    assert!(now["feed"].as_array().unwrap().len() >= 5);
}

#[test]
fn the_snapshot_matches_on_an_empty_core_and_after_a_write() {
    let (c, dir) = loaded_core("empty");
    let same = |c: &Core| {
        assert_eq!(
            serde_json::to_string(&c.snapshot()).unwrap(),
            serde_json::to_string(&c.legacy_snapshot()).unwrap()
        );
    };
    same(&c);
    load(&c, &dir);
    same(&c);
    c.set_notice("later");
    same(&c);
}

#[test]
fn the_state_bytes_are_the_frozen_original_text_on_a_loaded_core() {
    let (c, dir) = loaded_core("bytes");
    load(&c, &dir);
    let want = serde_json::to_string(&c.legacy_snapshot()).unwrap();
    assert_eq!(String::from_utf8(c.snapshot_bytes()).unwrap(), want);
}

#[test]
fn the_state_bytes_ask_the_store_only_when_nothing_is_cached() {
    let (c, dir) = loaded_core("cached");
    assert!(c.snapshot_bytes_if_cached().is_none());
    let first = c.snapshot_bytes();
    assert_eq!(c.snapshot_bytes_if_cached().as_deref(), Some(&first[..]));
    load(&c, &dir);
    assert!(c.snapshot_bytes_if_cached().is_none());
}

#[test]
fn the_state_bytes_order_clip_ids_as_text_like_the_original() {
    let (c, dir) = loaded_core("clips");
    load(&c, &dir);
    for i in 0..12 {
        c.pc_text(format!("clip {i}")).unwrap();
    }
    let want = serde_json::to_string(&c.legacy_snapshot()).unwrap();
    assert_eq!(String::from_utf8(c.snapshot_bytes()).unwrap(), want);
    assert!(c.snapshot()["clips"].as_object().unwrap().len() >= 10);
}
