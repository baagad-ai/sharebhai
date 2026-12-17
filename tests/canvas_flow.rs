//! The PC side of the canvas flows: send results and retry, link opening,
//! file existence, pairing cancel, search kinds and setting errors.

use std::path::PathBuf;
use std::sync::Arc;

use phone_share::core::{Config, Core, Device, SystemSetting, Targets, now_ms};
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
            "sharebhai-canvas-{name}-{}-{}",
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

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    async fn state(&self) -> Value {
        self.http
            .get(self.url("/pc/api/state"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }

    async fn get(&self, path: &str) -> reqwest::Response {
        self.http.get(self.url(path)).send().await.unwrap()
    }

    async fn post(&self, path: &str, body: Value) -> reqwest::Response {
        self.http
            .post(self.url(path))
            .header("X-PS", "1")
            .json(&body)
            .send()
            .await
            .unwrap()
    }

    fn deliver(&self, item: u64) {
        let fr = self.core.file_for(item).unwrap();
        let mut dl = self.core.begin_download(&fr, 0);
        dl.add(fr.size as usize);
    }

    fn fail_on_the_phone(&self, dev: &Device, item: u64) {
        let ticket = self.core.create_ticket(dev, item).unwrap();
        assert!(self.core.redeem_ticket(&ticket).is_none());
    }
}

#[tokio::test]
async fn a_finished_send_says_sent_to_the_phone_once_every_phone_has_it() {
    let h = Harness::start("sent").await;
    let a = h.pair("iPhone");
    let src = h.file("report.pdf", b"%PDF");
    assert_eq!(h.state().await["sendOutcome"]["kind"], "none");

    let items = h
        .core
        .offer_path(&src, &Targets::Devices(vec![a.id.clone()]))
        .unwrap();
    assert_eq!(h.state().await["sendOutcome"]["kind"], "none");
    h.deliver(items[0].id);
    assert_eq!(
        h.state().await["sendOutcome"],
        json!({ "id": 1, "kind": "sent", "text": "Sent to iPhone", "itemId": null })
    );

    let b = h.pair("Pixel 8");
    let items = h.core.offer_path(&src, &Targets::All).unwrap();
    assert_eq!(items.len(), 2);
    h.deliver(items[0].id);
    assert_eq!(
        h.state().await["sendOutcome"]["id"],
        1,
        "one phone of two is not yet a result"
    );
    h.deliver(items[1].id);
    assert_eq!(
        h.state().await["sendOutcome"],
        json!({ "id": 2, "kind": "sent", "text": "Sent to All phones", "itemId": null })
    );
    let _ = b;
}

#[tokio::test]
async fn a_file_that_vanished_before_the_phone_asked_is_a_failed_send() {
    let h = Harness::start("failed").await;
    let a = h.pair("iPhone");
    let src = h.file("report.pdf", b"%PDF");
    let items = h
        .core
        .offer_path(&src, &Targets::Devices(vec![a.id.clone()]))
        .unwrap();
    let id = items[0].id;
    std::fs::remove_file(&src).unwrap();
    h.fail_on_the_phone(&a, id);

    let s = h.state().await;
    assert_eq!(
        s["sendOutcome"],
        json!({ "id": 1, "kind": "failed", "text": "Couldn't send report.pdf", "itemId": id })
    );
    let f = s["feed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap();
    assert_eq!(f["file"]["state"], "failed");
}

#[tokio::test]
async fn retry_offers_the_same_file_to_the_same_phone_or_says_it_is_gone() {
    let h = Harness::start("retry").await;
    let a = h.pair("iPhone");
    let _b = h.pair("Pixel 8");
    let src = h.file("report.pdf", b"%PDF");
    let items = h
        .core
        .offer_path(&src, &Targets::Devices(vec![a.id.clone()]))
        .unwrap();
    let id = items[0].id;

    let r = h
        .post(&format!("/pc/api/items/{id}/retry"), json!(null))
        .await;
    assert_eq!(r.status(), 409, "only a failed send can be retried");

    std::fs::remove_file(&src).unwrap();
    h.fail_on_the_phone(&a, id);
    let r = h
        .post(&format!("/pc/api/items/{id}/retry"), json!(null))
        .await;
    assert_eq!(r.status(), 409);
    assert!(r.text().await.unwrap().contains("no longer on this PC"));

    h.file("report.pdf", b"%PDF");
    let r = h
        .post(&format!("/pc/api/items/{id}/retry"), json!(null))
        .await;
    assert_eq!(r.status(), 204);
    let s = h.state().await;
    let f = s["feed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap();
    assert_eq!(f["file"]["state"], "offered");
    assert_eq!(f["deviceId"], a.id.as_str());
    assert_eq!(
        s["feed"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["kind"] == "file")
            .count(),
        1,
        "the same item, not a new one"
    );
    h.deliver(id);
    assert_eq!(
        h.state().await["sendOutcome"]["text"],
        "Sent to iPhone",
        "a retried send reports its own result"
    );

    let r = h.post("/pc/api/items/999999/retry", json!(null)).await;
    assert_eq!(r.status(), 404);
}

#[tokio::test]
async fn a_retry_for_a_phone_that_is_gone_is_refused() {
    let h = Harness::start("retry-gone").await;
    let a = h.pair("iPhone");
    let src = h.file("report.pdf", b"%PDF");
    let items = h
        .core
        .offer_path(&src, &Targets::Devices(vec![a.id.clone()]))
        .unwrap();
    let id = items[0].id;
    std::fs::remove_file(&src).unwrap();
    h.fail_on_the_phone(&a, id);
    h.file("report.pdf", b"%PDF");
    h.core.revoke(&a.id).unwrap();
    let r = h
        .post(&format!("/pc/api/items/{id}/retry"), json!(null))
        .await;
    assert_eq!(r.status(), 404);
    assert!(
        r.text().await.unwrap().contains("no longer paired"),
        "the line names the next step for a phone that is gone"
    );
    let r = h.post("/pc/api/items/424242/retry", json!(null)).await;
    assert_eq!(r.status(), 404);
}

#[tokio::test]
async fn a_retry_to_a_paired_phone_that_is_away_waits_for_it() {
    let h = Harness::start("retry-away").await;
    let a = h.pair("iPhone");
    let src = h.file("report.pdf", b"%PDF");
    let items = h
        .core
        .offer_path(&src, &Targets::Devices(vec![a.id.clone()]))
        .unwrap();
    let id = items[0].id;
    h.core.mark_connected(&a.id, true);
    std::fs::remove_file(&src).unwrap();
    h.fail_on_the_phone(&a, id);
    h.file("report.pdf", b"%PDF");
    h.core.mark_connected(&a.id, false);
    assert!(!h.core.is_connected(&a.id));
    let r = h
        .post(&format!("/pc/api/items/{id}/retry"), json!(null))
        .await;
    assert_eq!(
        r.status(),
        204,
        "an away phone is offered the file and waits"
    );
    let s = h.state().await;
    let f = s["feed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap();
    assert_eq!(f["file"]["state"], "offered");
}

#[tokio::test]
async fn the_exists_route_tells_whether_any_file_item_is_still_on_the_pc() {
    let h = Harness::start("exists").await;
    let a = h.pair("iPhone");
    let src = h.file("notes.zip", b"PK");
    let items = h
        .core
        .offer_path(&src, &Targets::Devices(vec![a.id.clone()]))
        .unwrap();
    let id = items[0].id;
    let r = h.get(&format!("/pc/api/files/{id}/exists")).await;
    assert_eq!(r.json::<Value>().await.unwrap(), json!({ "exists": true }));
    std::fs::remove_file(&src).unwrap();
    let r = h.get(&format!("/pc/api/files/{id}/exists")).await;
    assert_eq!(r.json::<Value>().await.unwrap(), json!({ "exists": false }));
    let r = h.get("/pc/api/files/424242/exists").await;
    assert_eq!(r.status(), 404);
    let text = h.core.pc_text("hello".into()).unwrap();
    let r = h.get(&format!("/pc/api/files/{}/exists", text.id)).await;
    assert_eq!(r.status(), 404, "a text item has no file");
}

#[tokio::test]
async fn open_url_refuses_anything_but_clean_web_addresses() {
    let h = Harness::start("openurl").await;
    for bad in [
        "javascript:alert(1)",
        "file:///C:/Windows/notepad.exe",
        "data:text/html,<b>x</b>",
        "ftp://example.com/a",
        "mailto:a@b.c",
        "//example.com",
        "http://",
        "https:///path",
        "http://exa mple.com",
        "https://example.com/\u{7}",
        "https://example.com/a\nb",
        "",
        "   ",
    ] {
        let r = h.post("/pc/api/open-url", json!({ "url": bad })).await;
        assert_eq!(r.status(), 400, "{bad:?} must be refused");
    }
}

#[tokio::test]
async fn a_waiting_phone_can_cancel_its_own_pairing_request() {
    let h = Harness::start("cancel").await;
    let token = h.core.pair_url().split("#t=").nth(1).unwrap().to_string();
    let (id, _) = h.core.pair(&token, "Pixel 8").unwrap();
    assert_eq!(h.state().await["pending"].as_array().unwrap().len(), 1);

    let r = h
        .http
        .delete(h.url(&format!("/api/pair/{id}")))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 204);
    assert!(h.state().await["pending"].as_array().unwrap().is_empty());
    assert_eq!(h.get(&format!("/api/pair/{id}")).await.status(), 404);
    let r = h
        .http
        .delete(h.url(&format!("/api/pair/{id}")))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404, "already gone");

    let token = h.core.pair_url().split("#t=").nth(1).unwrap().to_string();
    let (id, _) = h.core.pair(&token, "iPad").unwrap();
    h.core.approve(&id).unwrap();
    let r = h
        .http
        .delete(h.url(&format!("/api/pair/{id}")))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 409, "an approved phone is paired, not waiting");
    assert_eq!(h.state().await["devices"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_cancel_from_another_site_is_refused() {
    let h = Harness::start("cancel-origin").await;
    let token = h.core.pair_url().split("#t=").nth(1).unwrap().to_string();
    let (id, _) = h.core.pair(&token, "Pixel 8").unwrap();
    let r = h
        .http
        .delete(h.url(&format!("/api/pair/{id}")))
        .header("Origin", "https://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
    assert_eq!(h.state().await["pending"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn history_filters_cover_text_and_links() {
    let h = Harness::start("kinds").await;
    let a = h.pair("iPhone");
    h.core.pc_text("plain words".into()).unwrap();
    h.core.pc_text("https://example.com/a".into()).unwrap();
    let src = h.file("a.zip", b"PK");
    h.core
        .offer_path(&src, &Targets::Devices(vec![a.id.clone()]))
        .unwrap();

    let kinds = |filter: &'static str| {
        let h = &h;
        async move {
            let v: Value = h
                .get(&format!("/pc/api/items?filter={filter}"))
                .await
                .json()
                .await
                .unwrap();
            v["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["kind"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(kinds("text").await, ["text"]);
    assert_eq!(kinds("links").await, ["link"]);
    assert_eq!(kinds("files").await, ["file"]);
}

#[tokio::test]
async fn a_refused_start_with_windows_change_shows_under_the_row_and_clears_on_success() {
    let h = Harness::start("seterr").await;
    assert_eq!(h.state().await["settingErrors"], json!({}));

    h.core.note_system_setting(
        SystemSetting::StartWithWindows,
        true,
        Err("could not set sharebhai on Run: error 5".into()),
    );
    assert_eq!(
        h.state().await["settingErrors"]["startWithWindows"],
        "Windows did not accept the change. Try again, or turn it on in Settings \u{203a} Apps \u{203a} Startup."
    );
    h.core.note_system_setting(
        SystemSetting::ExplorerMenu,
        false,
        Err("could not remove key".into()),
    );
    let s = h.state().await;
    assert_eq!(
        s["settingErrors"]["explorerMenu"],
        "Windows did not accept the change. Try again, or restart sharebhai."
    );
    assert!(s["settingErrors"]["startWithWindows"].is_string());

    h.core
        .note_system_setting(SystemSetting::StartWithWindows, false, Ok(()));
    let s = h.state().await;
    assert!(s["settingErrors"]["startWithWindows"].is_null());
    assert!(s["settingErrors"]["explorerMenu"].is_string());
}

#[tokio::test]
async fn saying_the_setting_again_asks_for_another_try() {
    let h = Harness::start("setretry").await;
    assert!(!h.core.take_system_retry(SystemSetting::StartWithWindows));
    let r = h
        .post("/pc/api/settings", json!({ "startWithWindows": false }))
        .await;
    assert!(r.status().is_success());
    assert!(h.core.take_system_retry(SystemSetting::StartWithWindows));
    assert!(
        !h.core.take_system_retry(SystemSetting::StartWithWindows),
        "one request, one retry"
    );
    assert!(!h.core.take_system_retry(SystemSetting::ExplorerMenu));
}
