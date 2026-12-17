//! Files that arrive by command line (Explorer's right-click menu) or by drop:
//! offered to a phone that may be away, or kept on the shelf. Never copied.

use std::path::PathBuf;
use std::sync::Arc;

use phone_share::core::{Config, Core, Device, now_ms};
use phone_share::menu::{self, Batcher, Cli, SendTarget};
use phone_share::store::Store;
use phone_share::{net, server};
use serde_json::{Value, json};

struct Harness {
    core: Arc<Core>,
    port: u16,
    root: PathBuf,
    http: reqwest::Client,
}

impl Harness {
    async fn start(name: &str) -> Harness {
        let root = std::env::temp_dir().join(format!(
            "sharebhai-menu-{name}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let listener = net::bind_loopback(0..=0).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let cfg = Config {
            clipboard: false,
            receive_dir: Some(root.join("received")),
            ..Config::default()
        };
        let core =
            Core::new(cfg, port, None).with_store(Store::open(&root.join("history.db")).unwrap());
        let core = Arc::new(core);
        tokio::spawn(server::serve(listener, core.clone()));
        Harness {
            core,
            port,
            root,
            http: reqwest::Client::new(),
        }
    }

    fn pair(&self, name: &str) -> Device {
        let token = self
            .core
            .pair_url()
            .split("#t=")
            .nth(1)
            .unwrap()
            .to_string();
        let (id, _) = self.core.pair(&token, name).unwrap();
        self.core.approve(&id).unwrap()
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let dir = self.root.join("source");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    async fn state(&self) -> Value {
        self.http
            .get(format!("http://127.0.0.1:{}/pc/api/state", self.port))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }

    async fn post(&self, path: &str, body: Value) -> reqwest::Response {
        self.http
            .post(format!("http://127.0.0.1:{}{path}", self.port))
            .header("X-PS", "1")
            .json(&body)
            .send()
            .await
            .unwrap()
    }
}

/// Run an argument list the way the app does.
fn run_args(h: &Harness, args: &[&str]) {
    let cli = menu::parse_args(args.iter().map(|s| s.to_string())).unwrap();
    let Cli::Send { target, path } = cli else {
        panic!("not a send");
    };
    h.core.send_paths(&target, &[path]);
}

#[tokio::test]
async fn a_right_click_to_one_phone_offers_the_file_and_it_waits_if_the_phone_is_away() {
    let h = Harness::start("device").await;
    let dev = h.pair("Pixel 8");
    let src = h.file("photo.jpg", b"jpeg bytes");
    run_args(
        &h,
        &["sharebhai.exe", "--send", &dev.id, src.to_str().unwrap()],
    );

    let s = h.state().await;
    let f = s["feed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "file")
        .unwrap();
    assert_eq!(f["file"]["state"], "offered");
    assert_eq!(f["deviceId"], dev.id.as_str());
    assert_eq!(
        s["devices"][0]["connected"], false,
        "the phone is away, so it waits"
    );
    assert_eq!(s["notice"]["text"], "Sending photo.jpg to Pixel 8");
    assert_eq!(s["notice"]["id"], 1);
    // The file was not copied anywhere: the receive folder was never made.
    assert!(!h.root.join("received").exists());
    assert!(src.is_file());
}

#[tokio::test]
async fn several_invocations_become_one_offer_group_and_one_notice() {
    let h = Harness::start("batch").await;
    let _a = h.pair("Pixel 8");
    let _b = h.pair("iPad");
    let paths: Vec<PathBuf> = (1..=3)
        .map(|i| h.file(&format!("p{i}.jpg"), b"x"))
        .collect();
    // Explorer starts the command once per file, a few milliseconds apart.
    let mut batcher = Batcher::default();
    for (i, p) in paths.iter().enumerate() {
        batcher.push(SendTarget::All, p.clone(), i as u64 * 40);
    }
    assert!(batcher.ready(300).is_empty(), "still arriving");
    let groups = batcher.ready(40 * 2 + menu::QUIET_MS);
    assert_eq!(groups.len(), 1);
    let (target, files) = &groups[0];
    let out = h.core.send_paths(target, files);
    assert_eq!(out.offered, 3);
    assert_eq!(out.items.len(), 6, "three files for each of two phones");
    let s = h.state().await;
    assert_eq!(s["notice"]["text"], "Sending 3 files to All phones");
    assert_eq!(s["notice"]["id"], 1, "one notice for the whole group");
}

#[tokio::test]
async fn the_shelf_keeps_the_path_and_survives_clearing_and_retention() {
    let h = Harness::start("shelf").await;
    let dev = h.pair("Pixel 8");
    let src = h.file("keep.pdf", b"%PDF");
    run_args(&h, &["--send", "shelf", src.to_str().unwrap()]);
    let s = h.state().await;
    let shelf = s["feed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["file"]["state"] == "shelf")
        .unwrap();
    let id = shelf["id"].as_u64().unwrap();
    assert_eq!(s["notice"]["text"], "Kept keep.pdf on the shelf");
    assert!(!h.root.join("received").exists(), "the shelf never copies");
    assert_eq!(
        s["historyCounts"],
        json!({ "total": 1, "unpinned": 0, "pinned": 0, "shelf": 1 })
    );

    // Clearing history and ageing everything out leave the shelf alone.
    assert!(
        h.post("/pc/api/items/clear-unpinned", json!({}))
            .await
            .status()
            .is_success()
    );
    h.core.prune_at(now_ms() + 400 * 86_400_000, 1, 10);
    assert_eq!(h.state().await["feed"].as_array().unwrap().len(), 1);

    // Sending it from the shelf offers it and takes it off the shelf. The file stays.
    let r = h
        .post(
            &format!("/pc/api/files/{id}/send"),
            json!({ "devices": [dev.id] }),
        )
        .await;
    assert!(r.status().is_success());
    let s = h.state().await;
    let states: Vec<&str> = s["feed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["file"]["state"].as_str().unwrap())
        .collect();
    assert_eq!(states, ["offered"]);
    assert!(src.is_file());
}

#[tokio::test]
async fn folders_and_unknown_phones_are_refused_quietly() {
    let h = Harness::start("refuse").await;
    let _ = h.pair("Pixel 8");
    let dir = h.root.join("source").join("a folder");
    std::fs::create_dir_all(&dir).unwrap();
    let out = h
        .core
        .send_paths(&SendTarget::All, std::slice::from_ref(&dir));
    assert_eq!((out.offered, out.refused), (0, 1));
    assert_eq!(
        h.state().await["notice"]["text"],
        "Folders are skipped. Only files can be sent."
    );

    // A folder dropped with a file: the file goes, the folder is mentioned.
    let f = h.file("ok.txt", b"x");
    let out = h.core.send_paths(&SendTarget::All, &[dir, f]);
    assert_eq!((out.offered, out.refused), (1, 1));
    assert!(
        h.state().await["notice"]["text"]
            .as_str()
            .unwrap()
            .ends_with("Folders were skipped.")
    );

    // A phone that has been unpaired since the menu was written.
    let f = h.file("late.txt", b"x");
    let out = h.core.send_paths(&SendTarget::Device("gone".into()), &[f]);
    assert_eq!(out.items.len(), 0);
    assert_eq!(
        h.state().await["notice"]["text"],
        "That phone is no longer paired. Pair it again, then send again."
    );
}

#[tokio::test]
async fn the_explorer_menu_lists_the_paired_devices_and_can_be_switched_off() {
    let h = Harness::start("menu").await;
    let s = h.state().await;
    assert_eq!(s["explorerMenu"], true, "on by default");
    let a = h.pair("Pixel 8");
    let b = h.pair("iPad");
    let exe = PathBuf::from(r"C:\apps\sharebhai.exe");
    let keys = menu::menu_keys(menu::VERB_DEV, &exe, &h.core.devices_list());
    let cmds: Vec<&str> = keys
        .iter()
        .filter(|k| k.path.ends_with("command"))
        .map(|k| k.values[0].1.as_str())
        .collect();
    assert_eq!(cmds.len(), 4, "all devices, two phones, the shelf");
    assert!(
        cmds.iter()
            .any(|c| c.contains(&format!("--send {} ", a.id)))
    );
    assert!(
        cmds.iter()
            .any(|c| c.contains(&format!("--send {} ", b.id)))
    );
    // Every command parses back to the target it was written for.
    for c in &cmds {
        let args: Vec<String> = c
            .split_whitespace()
            .skip(1)
            .map(|s| s.trim_matches('"').to_string())
            .collect();
        let parsed = menu::parse_args(args).unwrap();
        assert!(matches!(parsed, Cli::Send { .. }), "{c}");
    }
    let r = h
        .post("/pc/api/settings", json!({ "explorerMenu": false }))
        .await;
    assert!(r.status().is_success());
    assert_eq!(h.state().await["explorerMenu"], false);
}

fn changes(rx: &mut tokio::sync::broadcast::Receiver<phone_share::core::Event>) -> (bool, bool) {
    use phone_share::core::Event;
    let (mut changed, mut revoked) = (false, false);
    while let Ok(e) = rx.try_recv() {
        match e {
            Event::Changed => changed = true,
            Event::Revoked(_) => revoked = true,
            _ => {}
        }
    }
    (changed, revoked)
}

#[tokio::test]
async fn pairing_and_revoking_a_phone_signal_a_change_and_change_the_menu() {
    let h = Harness::start("rewrite").await;
    let exe = PathBuf::from(r"C:\apps\sharebhai.exe");
    let mut rx = h.core.subscribe();
    let none = menu::menu_keys(menu::VERB_DEV, &exe, &h.core.devices_list());
    let dev = h.pair("Pixel 8");
    let (changed, _) = changes(&mut rx);
    assert!(changed, "approving a phone must wake the menu writer");
    let one = menu::menu_keys(menu::VERB_DEV, &exe, &h.core.devices_list());
    assert_ne!(none, one);
    h.core.revoke(&dev.id).unwrap();
    let (changed, revoked) = changes(&mut rx);
    assert!(
        changed && revoked,
        "revoking a phone must wake the menu writer"
    );
    assert_eq!(
        menu::menu_keys(menu::VERB_DEV, &exe, &h.core.devices_list()),
        none
    );
}

#[tokio::test]
async fn a_pick_waits_for_a_choice_then_sends_or_is_cancelled() {
    let h = Harness::start("pick").await;
    let dev = h.pair("Pixel 8");
    let a = h.file("a.txt", b"a");
    let b = h.file("b.txt", b"b");
    let dir = h.root.join("source").join("a folder");
    std::fs::create_dir_all(&dir).unwrap();

    assert!(h.state().await["pick"].is_null());
    h.core.begin_pick(vec![a.clone(), b.clone(), dir.clone()]);
    let s = h.state().await;
    assert_eq!(
        s["pick"],
        json!({ "count": 2, "name": "a.txt", "folders": 1 })
    );

    let r = h.post("/pc/api/pick", json!({ "target": "bad id!" })).await;
    assert_eq!(r.status(), 400);
    assert!(
        !h.state().await["pick"].is_null(),
        "a bad target keeps the pick"
    );

    let r = h.post("/pc/api/pick", json!({ "target": dev.id })).await;
    assert!(r.status().is_success());
    let s = h.state().await;
    assert!(s["pick"].is_null());
    let offered = s["feed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["file"]["state"] == "offered")
        .count();
    assert_eq!(offered, 2);
    assert_eq!(
        s["notice"]["text"],
        "Sending 2 files to Pixel 8. Folders were skipped."
    );

    let r = h.post("/pc/api/pick", json!({ "target": "shelf" })).await;
    assert_eq!(r.status(), 409, "nothing is waiting");

    h.core.begin_pick(vec![a.clone()]);
    h.core.begin_pick(vec![b.clone()]);
    assert_eq!(
        h.state().await["pick"]["name"],
        "b.txt",
        "a new pick replaces the old"
    );
    let r = h.post("/pc/api/pick", json!({ "target": null })).await;
    assert!(r.status().is_success());
    let s = h.state().await;
    assert!(s["pick"].is_null());
    assert_eq!(
        s["feed"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["kind"] == "file")
            .count(),
        2,
        "cancel sends nothing"
    );

    h.core.begin_pick(vec![dir]);
    let s = h.state().await;
    assert!(s["pick"].is_null(), "only folders: nothing to choose for");
    assert_eq!(
        s["notice"]["text"],
        "Folders are skipped. Only files can be sent."
    );
}

#[tokio::test]
async fn a_pick_for_one_unpaired_phone_stays_open_with_a_line_under_that_target() {
    let h = Harness::start("pick-gone").await;
    let a = h.file("a.txt", b"a");
    h.core.begin_pick(vec![a]);
    let r = h.post("/pc/api/pick", json!({ "target": "gone" })).await;
    assert!(r.status().is_success());
    let s = h.state().await;
    assert_eq!(s["pick"]["name"], "a.txt", "the pick stays open");
    assert_eq!(
        s["pick"]["errors"]["gone"],
        "That phone is no longer paired. Pair it again, then send again."
    );
    assert_eq!(
        s["notice"]["id"], 0,
        "the line is in the picker, not a notice"
    );
}

#[tokio::test]
async fn a_pick_whose_file_vanished_stays_open_and_names_the_file() {
    let h = Harness::start("pick-vanished").await;
    let dev = h.pair("Pixel 8");
    let a = h.file("report.pdf", b"%PDF");
    h.core.begin_pick(vec![a.clone()]);
    std::fs::remove_file(&a).unwrap();

    let r = h.post("/pc/api/pick", json!({ "target": "shelf" })).await;
    assert!(r.status().is_success());
    let s = h.state().await;
    assert_eq!(s["pick"]["count"], 1);
    assert_eq!(
        s["pick"]["errors"],
        json!({ "shelf": "Could not keep report.pdf. The file is no longer there." })
    );

    let r = h.post("/pc/api/pick", json!({ "target": dev.id })).await;
    assert!(r.status().is_success());
    let s = h.state().await;
    assert_eq!(
        s["pick"]["errors"][dev.id.as_str()],
        "Could not send report.pdf. The file is no longer there."
    );
    assert!(
        s["pick"]["errors"]["shelf"].is_string(),
        "each target keeps its own line"
    );
    assert_eq!(s["notice"]["id"], 0);

    let r = h.post("/pc/api/pick", json!({ "target": null })).await;
    assert!(r.status().is_success());
    assert!(h.state().await["pick"].is_null(), "Cancel still closes it");
}

#[tokio::test]
async fn a_pick_closes_once_a_target_takes_the_files() {
    let h = Harness::start("pick-recovers").await;
    let dev = h.pair("Pixel 8");
    let a = h.file("a.txt", b"a");
    h.core.begin_pick(vec![a]);
    let r = h.post("/pc/api/pick", json!({ "target": "gone" })).await;
    assert!(r.status().is_success());
    assert!(h.state().await["pick"]["errors"]["gone"].is_string());
    let r = h.post("/pc/api/pick", json!({ "target": dev.id })).await;
    assert!(r.status().is_success());
    let s = h.state().await;
    assert!(s["pick"].is_null());
    assert_eq!(s["notice"]["text"], "Sending a.txt to Pixel 8");
}
