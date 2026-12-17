//! Saved history over HTTP: it survives a restart, retention, pins, boards,
//! delete, clear and search, and private copies are skipped.

use std::path::PathBuf;
use std::sync::Arc;

use phone_share::clipboard::{self, PrivacyMarks};
use phone_share::core::{Config, Core, now_ms};
use phone_share::store::Store;
use phone_share::{net, server};
use serde_json::{Value, json};

struct Harness {
    core: Arc<Core>,
    port: u16,
    http: reqwest::Client,
}

impl Harness {
    async fn start(path: Option<&PathBuf>) -> Harness {
        let listener = net::bind_loopback(0..=0).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let cfg = Config {
            clipboard: false,
            ..Config::default()
        };
        let mut core = Core::new(cfg, port, None);
        if let Some(p) = path {
            core = core.with_store(Store::open(p).unwrap());
        }
        let core = Arc::new(core);
        tokio::spawn(server::serve(listener, core.clone()));
        Harness {
            core,
            port,
            http: reqwest::Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    async fn get(&self, path: &str) -> Value {
        self.http
            .get(self.url(path))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }

    async fn post(&self, path: &str, body: Value) -> Value {
        let r = self
            .http
            .post(self.url(path))
            .header("X-PS", "1")
            .json(&body)
            .send()
            .await
            .unwrap();
        assert!(r.status().is_success(), "{path}: {}", r.status());
        r.json().await.unwrap_or(Value::Null)
    }

    async fn texts(&self) -> Vec<String> {
        let s = self.get("/pc/api/state").await;
        s["feed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["text"].as_str().unwrap().to_string())
            .collect()
    }

    fn add(&self, text: &str) -> u64 {
        self.core.pc_text(text.into()).unwrap().id
    }
}

fn temp_db(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "sharebhai-history-{name}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d.join("history.db")
}

#[tokio::test]
async fn history_pins_boards_and_settings_survive_a_restart() {
    let db = temp_db("restart");
    {
        let h = Harness::start(Some(&db)).await;
        let keep = h.add("keep me");
        h.add("plain");
        h.post(
            "/pc/api/items/pin",
            json!({ "ids": [keep], "pinned": true }),
        )
        .await;
        h.post(
            "/pc/api/items/board",
            json!({ "ids": [keep], "board": "  Addresses " }),
        )
        .await;
        h.post(
            "/pc/api/settings",
            json!({ "retentionDays": 7, "pcClipboardPush": true }),
        )
        .await;
    }
    let h = Harness::start(Some(&db)).await;
    let s = h.get("/pc/api/state").await;
    let feed = s["feed"].as_array().unwrap();
    assert_eq!(feed.len(), 2);
    assert_eq!(feed[0]["text"], "keep me");
    assert_eq!(feed[0]["pinned"], true);
    assert_eq!(feed[0]["board"], "Addresses");
    assert_eq!(s["boards"], json!([{ "name": "Addresses", "count": 1 }]));
    assert_eq!(s["retentionDays"], 7);
    assert_eq!(s["retentionCount"], 2000);
    assert_eq!(s["pcClipboardPush"], true);
    // New items carry on from the old ids.
    assert!(h.add("after restart") > feed[1]["id"].as_u64().unwrap());
}

#[tokio::test]
async fn retention_by_age_and_count_keeps_pins() {
    let h = Harness::start(None).await;
    let old_pin = h.add("old pin");
    h.post(
        "/pc/api/items/pin",
        json!({ "ids": [old_pin], "pinned": true }),
    )
    .await;
    for i in 0..15 {
        h.add(&format!("m{i}"));
    }
    // Count: lowering the cap through the settings endpoint prunes at once.
    h.post("/pc/api/settings", json!({ "retentionCount": 10 }))
        .await;
    let texts = h.texts().await;
    assert_eq!(texts.len(), 11);
    assert_eq!(texts[0], "old pin");
    assert_eq!(texts[1], "m5");

    // Age: 40 days later nothing unpinned is left, the pin is.
    let removed = h.core.prune_at(now_ms() + 40 * 86_400_000, 30, 2000);
    assert_eq!(removed, 10);
    assert_eq!(h.texts().await, ["old pin"]);
}

#[tokio::test]
async fn clear_unpinned_keeps_pins_and_delete_many_works() {
    let h = Harness::start(None).await;
    let ids: Vec<u64> = (0..6).map(|i| h.add(&format!("t{i}"))).collect();
    h.post(
        "/pc/api/items/pin",
        json!({ "ids": [ids[0], ids[1]], "pinned": true }),
    )
    .await;
    let s = h.get("/pc/api/state").await;
    assert_eq!(
        s["historyCounts"],
        json!({ "total": 6, "unpinned": 4, "pinned": 2, "shelf": 0 })
    );

    let r = h
        .post(
            "/pc/api/items/delete",
            json!({ "ids": [ids[2], ids[3], 9999] }),
        )
        .await;
    assert_eq!(r["deleted"], 2);
    let r = h.post("/pc/api/items/clear-unpinned", json!({})).await;
    assert_eq!(r["deleted"], 2);
    assert_eq!(h.texts().await, ["t0", "t1"]);

    // Unpin, then clear: now they go too.
    h.post(
        "/pc/api/items/pin",
        json!({ "ids": [ids[0], ids[1]], "pinned": false }),
    )
    .await;
    h.post("/pc/api/items/clear-unpinned", json!({})).await;
    assert!(h.texts().await.is_empty());
}

#[tokio::test]
async fn search_is_server_side_newest_first_and_paged() {
    let h = Harness::start(None).await;
    for i in 0..30 {
        h.add(&format!("note {i} about 100% milk"));
    }
    h.add("something else");
    let id = h.add("pinned milk");
    h.post("/pc/api/items/pin", json!({ "ids": [id], "pinned": true }))
        .await;

    let p1 = h.get("/pc/api/items?q=milk&limit=20").await;
    let items = p1["items"].as_array().unwrap();
    assert_eq!(items.len(), 20);
    assert_eq!(items[0]["text"], "pinned milk");
    let next = p1["next"].as_u64().unwrap();
    let p2 = h
        .get(&format!("/pc/api/items?q=milk&limit=20&before={next}"))
        .await;
    assert_eq!(p2["items"].as_array().unwrap().len(), 11);
    assert!(p2["next"].is_null());

    // A literal percent sign is not a wildcard.
    let pct = h.get("/pc/api/items?q=100%25").await;
    assert_eq!(pct["items"].as_array().unwrap().len(), 30);
    assert_eq!(h.get("/pc/api/items?q=100%25x").await["items"], json!([]));
    // Pinned filter and board filter.
    let pinned = h.get("/pc/api/items?pinned=true").await;
    assert_eq!(pinned["items"].as_array().unwrap().len(), 1);
    h.post(
        "/pc/api/items/board",
        json!({ "ids": [id], "board": "Groceries" }),
    )
    .await;
    let board = h.get("/pc/api/items?board=Groceries").await;
    assert_eq!(board["items"][0]["text"], "pinned milk");
    h.post("/pc/api/items/board", json!({ "ids": [id], "board": "" }))
        .await;
    assert_eq!(h.get("/pc/api/state").await["boards"], json!([]));
}

#[tokio::test]
async fn private_copies_are_skipped_and_the_page_is_told() {
    let h = Harness::start(None).await;
    let token = h.core.pair_url().split("#t=").nth(1).unwrap().to_string();
    let (request, _) = h.core.pair(&token, "phone").unwrap();
    h.core.approve(&request).unwrap();
    let private = PrivacyMarks {
        cloud: Some(0),
        ..PrivacyMarks::default()
    };
    clipboard::on_change(&h.core, move || private, || Some("hunter2".into()));
    clipboard::on_change(&h.core, PrivacyMarks::default, || Some("fine".into()));
    let s = h.get("/pc/api/state").await;
    assert!(s["privateSkippedAt"].as_u64().unwrap() > 0);
    assert_eq!(h.texts().await, ["fine"]);
}

#[tokio::test]
async fn item_routes_refuse_foreign_requests() {
    let h = Harness::start(None).await;
    let id = h.add("x");
    let r = h
        .http
        .post(h.url("/pc/api/items/delete"))
        .json(&json!({ "ids": [id] }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403, "needs X-PS");
    let r = h
        .http
        .post(h.url("/pc/api/items/delete"))
        .header("X-PS", "1")
        .header("Origin", "http://evil.example")
        .json(&json!({ "ids": [id] }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
    assert_eq!(h.texts().await, ["x"]);
}
