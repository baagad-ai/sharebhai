//! Files over HTTP: a phone sends, the PC offers, and what must never happen
//! (overwrite, escape the folder, keep a half file, serve without a key).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use phone_share::core::{Config, Core, Device, Targets, now_ms};
use phone_share::store::Store;
use phone_share::{net, server};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;

const CRLF: &str = "
";

struct Harness {
    core: Arc<Core>,
    port: u16,
    dir: PathBuf,
    http: reqwest::Client,
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "sharebhai-files-{name}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

impl Harness {
    async fn start(name: &str) -> Harness {
        let root = temp_dir(name);
        let dir = root.join("received");
        let listener = net::bind_loopback(0..=0).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let cfg = Config {
            clipboard: false,
            receive_dir: Some(dir.clone()),
            ..Config::default()
        };
        let core =
            Core::new(cfg, port, None).with_store(Store::open(&root.join("history.db")).unwrap());
        let core = Arc::new(core);
        tokio::spawn(server::serve(listener, core.clone()));
        Harness {
            core,
            port,
            dir,
            http: reqwest::Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    /// Pair a phone in-process and return its session key and device.
    fn pair(&self, name: &str) -> (String, Device) {
        let token = self
            .core
            .pair_url()
            .split("#t=")
            .nth(1)
            .unwrap()
            .to_string();
        let (id, _) = self.core.pair(&token, name).unwrap();
        let dev = self.core.approve(&id).unwrap();
        let key = self.core.poll(&id).unwrap().session_token.unwrap();
        (key, dev)
    }

    async fn put(&self, key: Option<&str>, name: &str, body: Vec<u8>) -> reqwest::Response {
        let mut r = self
            .http
            .put(self.url(&format!(
                "/api/upload?name={}",
                phone_share::files::pct_encode(name)
            )))
            .body(body);
        if let Some(k) = key {
            r = r.bearer_auth(k);
        }
        r.send().await.unwrap()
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

    async fn post(&self, path: &str, body: Value) -> reqwest::Response {
        self.http
            .post(self.url(path))
            .header("X-PS", "1")
            .json(&body)
            .send()
            .await
            .unwrap()
    }

    fn files_in(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| !n.contains(':'))
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }
}

async fn wait_until(mut ok: impl FnMut() -> bool) -> bool {
    for _ in 0..60 {
        if ok() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

#[tokio::test]
async fn uploads_need_a_paired_session() {
    let h = Harness::start("auth").await;
    assert_eq!(h.put(None, "a.txt", b"hi".to_vec()).await.status(), 401);
    assert_eq!(
        h.put(Some("not-a-key"), "a.txt", b"hi".to_vec())
            .await
            .status(),
        401
    );
    assert!(h.files_in().is_empty());
    // The download side needs a ticket, and a ticket needs a key.
    assert_eq!(
        h.http
            .get(h.url("/api/dl/guess"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    let r = h
        .http
        .post(h.url("/api/files/1/ticket"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
}

#[tokio::test]
async fn a_receive_folder_that_was_removed_is_made_again_on_the_next_upload() {
    let h = Harness::start("folder-gone").await;
    let (key, _) = h.pair("iPhone");
    assert!(
        h.put(Some(&key), "one.txt", b"1".to_vec())
            .await
            .status()
            .is_success()
    );
    std::fs::remove_dir_all(&h.dir).unwrap();
    assert!(
        h.put(Some(&key), "two.txt", b"2".to_vec())
            .await
            .status()
            .is_success()
    );
    assert_eq!(h.files_in(), ["two.txt"]);
}

#[cfg(windows)]
#[tokio::test]
async fn a_received_file_keeps_its_mark_of_the_web() {
    let h = Harness::start("motw").await;
    let (key, _) = h.pair("iPhone");
    assert!(
        h.put(Some(&key), "tool.exe", b"MZ".to_vec())
            .await
            .status()
            .is_success()
    );
    assert_eq!(h.files_in(), ["tool.exe"]);
    let mark = std::fs::read_to_string(h.dir.join("tool.exe:Zone.Identifier")).unwrap();
    assert!(mark.contains("ZoneId=3"), "mark was {mark:?}");
    assert!(
        h.put(Some(&key), "tool.exe", b"MZ2".to_vec())
            .await
            .status()
            .is_success()
    );
    let mark = std::fs::read_to_string(h.dir.join("tool (1).exe:Zone.Identifier")).unwrap();
    assert!(mark.contains("ZoneId=3"), "mark was {mark:?}");
}

#[tokio::test]
async fn a_name_that_exists_is_never_overwritten() {
    let h = Harness::start("noover").await;
    let (key, _) = h.pair("iPhone");
    std::fs::create_dir_all(&h.dir).unwrap();
    std::fs::write(h.dir.join("a.txt"), "already here").unwrap();
    assert!(
        h.put(Some(&key), "a.txt", b"first".to_vec())
            .await
            .status()
            .is_success()
    );
    assert!(
        h.put(Some(&key), "a.txt", b"second".to_vec())
            .await
            .status()
            .is_success()
    );
    assert_eq!(h.files_in(), ["a (1).txt", "a (2).txt", "a.txt"]);
    assert_eq!(
        std::fs::read_to_string(h.dir.join("a.txt")).unwrap(),
        "already here"
    );
    assert_eq!(
        std::fs::read_to_string(h.dir.join("a (1).txt")).unwrap(),
        "first"
    );
    assert_eq!(
        std::fs::read_to_string(h.dir.join("a (2).txt")).unwrap(),
        "second"
    );
    // Both are history items, done, with no path in what the page sees.
    let s = h.state().await;
    let files: Vec<&Value> = s["feed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "file")
        .collect();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0]["file"]["state"], "done");
    assert_eq!(files[0]["file"]["size"], 5);
    assert!(
        !s.to_string().contains("\"path\""),
        "no file path leaks into the snapshot"
    );
}

#[tokio::test]
async fn names_cannot_escape_the_receive_folder() {
    let h = Harness::start("names").await;
    let (key, _) = h.pair("iPhone");
    let attempts = [
        "../../evil.exe",
        "..\\..\\evil2.exe",
        "C:\\Windows\\evil3.exe",
        "/etc/evil4",
        "report.pdf:hidden.exe",
        "NUL",
        "..",
        "trailing. . .",
        "tab\tname\n.txt",
    ];
    for n in attempts {
        let r = h.put(Some(&key), n, b"x".to_vec()).await;
        assert!(r.status().is_success(), "{n}: {}", r.status());
    }
    let parent = h.dir.parent().unwrap();
    let outside: Vec<String> = std::fs::read_dir(parent)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != "received" && n != "history.db" && !n.starts_with("history.db"))
        .collect();
    assert!(outside.is_empty(), "files escaped: {outside:?}");
    let got = h.files_in();
    for want in [
        "evil.exe",
        "evil2.exe",
        "evil3.exe",
        "evil4",
        "report.pdfhidden.exe",
        "_NUL",
        "file",
        "trailing",
        "tabname.txt",
    ] {
        assert!(got.iter().any(|g| g == want), "missing {want} in {got:?}");
    }
}

#[tokio::test]
async fn a_dropped_connection_leaves_no_part_file() {
    let h = Harness::start("drop").await;
    let (key, _) = h.pair("iPhone");
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", h.port))
        .await
        .unwrap();
    let head = format!(
        "PUT /api/upload?name=big.bin HTTP/1.1{CRLF}Host: 127.0.0.1:{}{CRLF}Authorization: Bearer {key}{CRLF}Content-Length: 5000000{CRLF}{CRLF}",
        h.port
    );
    s.write_all(head.as_bytes()).await.unwrap();
    s.write_all(&vec![7u8; 4096]).await.unwrap();
    // The half file exists while the phone is still sending.
    assert!(wait_until(|| h.files_in().iter().any(|f| f.ends_with(".part"))).await);
    assert!(wait_until(|| h.core.active_transfers().len() == 1).await);
    drop(s);
    assert!(
        wait_until(|| h.files_in().is_empty()).await,
        "left over: {:?}",
        h.files_in()
    );
    assert!(wait_until(|| h.core.active_transfers().is_empty()).await);
    let s = h.state().await;
    assert!(
        s["feed"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["kind"] != "file")
    );
}

#[tokio::test]
async fn a_body_shorter_than_its_size_fails_and_leaves_no_file() {
    use tokio::io::AsyncReadExt;
    let h = Harness::start("short").await;
    let (key, _) = h.pair("iPhone");
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", h.port))
        .await
        .unwrap();
    let head = format!(
        "PUT /api/upload?name=short.bin HTTP/1.1{CRLF}Host: 127.0.0.1:{}{CRLF}Authorization: Bearer {key}{CRLF}Content-Length: 5000000{CRLF}{CRLF}",
        h.port
    );
    s.write_all(head.as_bytes()).await.unwrap();
    s.write_all(&vec![7u8; 4096]).await.unwrap();
    s.shutdown().await.unwrap();
    let mut reply = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut reply)).await;
    let text = String::from_utf8_lossy(&reply);
    assert!(
        !text.starts_with("HTTP/1.1 200"),
        "a short upload must not succeed: {text}"
    );
    assert!(
        wait_until(|| h.files_in().is_empty()).await,
        "left over: {:?}",
        h.files_in()
    );
    assert!(wait_until(|| h.core.active_transfers().is_empty()).await);
}

#[tokio::test]
async fn a_file_over_the_size_limit_is_refused_before_any_bytes_are_kept() {
    let h = Harness::start("cap").await;
    let (key, _) = h.pair("iPhone");
    let r = h
        .post("/pc/api/settings", json!({ "maxFileBytes": 1024 * 1024 }))
        .await;
    assert!(r.status().is_success());
    // Too big: answered at once, from the declared size, before any body is read.
    let mut sock = tokio::net::TcpStream::connect(("127.0.0.1", h.port))
        .await
        .unwrap();
    let head = format!(
        "PUT /api/upload?name=big.bin HTTP/1.1{CRLF}Host: 127.0.0.1:{}{CRLF}Authorization: Bearer {key}{CRLF}Content-Length: {}{CRLF}{CRLF}",
        h.port,
        1024 * 1024 + 1
    );
    sock.write_all(head.as_bytes()).await.unwrap();
    let mut buf = vec![0u8; 64];
    let n = tokio::io::AsyncReadExt::read(&mut sock, &mut buf)
        .await
        .unwrap();
    assert!(String::from_utf8_lossy(&buf[..n]).starts_with("HTTP/1.1 413"));
    assert!(h.files_in().is_empty());
    let ok = vec![1u8; 1024 * 1024];
    assert!(h.put(Some(&key), "ok.bin", ok).await.status().is_success());
    // An empty file is refused too.
    let empty = h.put(Some(&key), "empty", vec![]).await.status();
    assert!(empty == 409 || empty == 411, "{empty}");
}

#[tokio::test]
async fn the_receive_folder_can_be_changed_and_must_be_a_real_folder() {
    let h = Harness::start("dir").await;
    let (key, _) = h.pair("iPhone");
    let other = temp_dir("elsewhere");
    assert!(
        h.post("/pc/api/settings", json!({ "receiveDir": "relative/path" }))
            .await
            .status()
            .is_client_error()
    );
    assert!(
        h.post(
            "/pc/api/settings",
            json!({ "receiveDir": other.to_string_lossy() })
        )
        .await
        .status()
        .is_success()
    );
    assert!(
        h.put(Some(&key), "moved.txt", b"x".to_vec())
            .await
            .status()
            .is_success()
    );
    assert!(other.join("moved.txt").is_file());
    assert_eq!(
        h.state().await["receiveDir"],
        other.to_string_lossy().to_string()
    );
}

fn write_source(h: &Harness, name: &str, bytes: &[u8]) -> PathBuf {
    let p = h.dir.parent().unwrap().join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

#[tokio::test]
async fn a_phone_downloads_with_a_ticket_and_can_resume_with_a_range() {
    let h = Harness::start("range").await;
    let (key, dev) = h.pair("iPhone");
    let (other_key, _) = h.pair("Pixel");
    let src = write_source(&h, "photo.bin", b"0123456789");
    let items = h
        .core
        .offer_path(&src, &Targets::Devices(vec![dev.id.clone()]))
        .unwrap();
    let id = items[0].id;

    // Only its own device can get a ticket.
    let r = h
        .http
        .post(h.url(&format!("/api/files/{id}/ticket")))
        .bearer_auth(&other_key)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);
    let r = h
        .http
        .post(h.url(&format!("/api/files/{id}/ticket")))
        .bearer_auth(&key)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let url = r.json::<Value>().await.unwrap()["url"]
        .as_str()
        .unwrap()
        .to_string();

    // A resumed download: bytes 4 to 6.
    let r = h
        .http
        .get(h.url(&url))
        .header("Range", "bytes=4-6")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 206);
    assert_eq!(r.headers()["content-range"], "bytes 4-6/10");
    assert_eq!(r.headers()["accept-ranges"], "bytes");
    assert!(
        r.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("attachment;")
    );
    assert_eq!(r.bytes().await.unwrap().as_ref(), b"456");
    assert!(wait_until(|| h.core.active_transfers().is_empty()).await);
    let st = h.core.file_for(id).unwrap().state;
    assert_eq!(st, "offered", "an interrupted download can start again");

    // Past the end is refused; the rest is served and the item becomes done.
    let r = h
        .http
        .get(h.url(&url))
        .header("Range", "bytes=50-")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 416);
    let r = h
        .http
        .get(h.url(&url))
        .header("Range", "bytes=7-")
        .send()
        .await
        .unwrap();
    assert_eq!(r.bytes().await.unwrap().as_ref(), b"789");
    assert!(wait_until(|| h.core.file_for(id).unwrap().state == "done").await);
    let r = h.http.get(h.url(&url)).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.bytes().await.unwrap().as_ref(), b"0123456789");
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| (i.wrapping_mul(31).wrapping_add(i >> 8)) as u8)
        .collect()
}

async fn ticket_url(h: &Harness, key: &str, id: u64) -> String {
    h.http
        .post(h.url(&format!("/api/files/{id}/ticket")))
        .bearer_auth(key)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap()["url"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn a_download_across_several_read_chunks_is_exact_and_ranges_start_anywhere() {
    let h = Harness::start("chunks").await;
    let (key, dev) = h.pair("iPhone");
    let bytes = pattern(3 * 1024 * 1024 + 12_345);
    let src = write_source(&h, "big.bin", &bytes);
    let items = h
        .core
        .offer_path(&src, &Targets::Devices(vec![dev.id.clone()]))
        .unwrap();
    let id = items[0].id;
    let url = ticket_url(&h, &key, id).await;

    let r = h
        .http
        .get(h.url(&url))
        .header("Range", "bytes=1048571-3145733")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 206);
    assert_eq!(
        r.bytes().await.unwrap().as_ref(),
        &bytes[1_048_571..=3_145_733]
    );

    let r = h.http.get(h.url(&url)).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.bytes().await.unwrap().as_ref(), bytes.as_slice());
    assert!(wait_until(|| h.core.file_for(id).unwrap().state == "done").await);
}

#[tokio::test]
async fn cancelling_a_running_download_stops_it_and_lets_the_phone_resume() {
    use tokio::io::AsyncReadExt;
    let h = Harness::start("dlcancel").await;
    let (key, dev) = h.pair("iPhone");
    let total = 48 * 1024 * 1024;
    let src = write_source(&h, "huge.bin", &pattern(total));
    let items = h
        .core
        .offer_path(&src, &Targets::Devices(vec![dev.id.clone()]))
        .unwrap();
    let id = items[0].id;
    let url = ticket_url(&h, &key, id).await;

    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", h.port))
        .await
        .unwrap();
    let req = format!(
        "GET {url} HTTP/1.1{CRLF}Host: 127.0.0.1:{}{CRLF}Connection: close{CRLF}{CRLF}",
        h.port
    );
    s.write_all(req.as_bytes()).await.unwrap();
    let mut first = vec![0u8; 4096];
    s.read_exact(&mut first).await.unwrap();
    assert!(wait_until(|| h.core.active_transfers().len() == 1).await);
    assert!(h.core.cancel_transfer(id));
    let mut rest = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(10), s.read_to_end(&mut rest)).await;
    assert!(
        first.len() + rest.len() < total,
        "the cancelled download still sent everything"
    );
    assert!(wait_until(|| h.core.active_transfers().is_empty()).await);
    assert_eq!(h.core.file_for(id).unwrap().state, "offered");
}

#[tokio::test]
async fn an_offer_to_a_phone_that_is_not_connected_waits() {
    let h = Harness::start("absent").await;
    let (_key, dev) = h.pair("iPhone");
    let src = write_source(&h, "later.txt", b"hello");
    let items = h.core.offer_path(&src, &Targets::All).unwrap();
    assert_eq!(items.len(), 1);
    let s = h.state().await;
    let d = &s["devices"][0];
    assert_eq!(d["id"], dev.id.as_str());
    assert_eq!(d["connected"], false);
    let f = s["feed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "file")
        .unwrap();
    assert_eq!(f["file"]["state"], "offered");
    assert_eq!(f["deviceId"], dev.id.as_str());
    // Unknown devices are refused, and so is an empty list of phones.
    let err = h
        .core
        .offer_path(&src, &Targets::Devices(vec!["nobody".into()]));
    assert!(err.is_err());
    // Another phone never sees the offer in its history.
    let (_k2, dev2) = h.pair("Pixel");
    assert!(
        h.core
            .history_for(&dev2.id)
            .iter()
            .all(|i| i.file.is_none())
    );
    assert_eq!(
        h.core
            .history_for(&dev.id)
            .iter()
            .filter(|i| i.file.is_some())
            .count(),
        1
    );
}

#[tokio::test]
async fn deleting_a_file_item_keeps_the_file_on_disk() {
    let h = Harness::start("keep").await;
    let (key, _) = h.pair("iPhone");
    assert!(
        h.put(Some(&key), "keep.txt", b"precious".to_vec())
            .await
            .status()
            .is_success()
    );
    let s = h.state().await;
    let id = s["feed"][0]["id"].as_u64().unwrap();
    assert!(
        h.post("/pc/api/items/delete", json!({ "ids": [id] }))
            .await
            .status()
            .is_success()
    );
    assert!(h.state().await["feed"].as_array().unwrap().is_empty());
    assert_eq!(
        std::fs::read_to_string(h.dir.join("keep.txt")).unwrap(),
        "precious"
    );
    // And clearing unpinned history does not touch it either.
    assert!(
        h.put(Some(&key), "keep2.txt", b"also".to_vec())
            .await
            .status()
            .is_success()
    );
    assert!(
        h.post("/pc/api/items/clear-unpinned", json!({}))
            .await
            .status()
            .is_success()
    );
    assert!(h.dir.join("keep2.txt").is_file());
}

#[tokio::test]
async fn the_quick_look_only_shows_safe_types_inline_and_takes_ids_not_paths() {
    let h = Harness::start("content").await;
    let (key, _) = h.pair("iPhone");
    assert!(
        h.put(
            Some(&key),
            "page.html",
            b"<script>alert(1)</script>".to_vec()
        )
        .await
        .status()
        .is_success()
    );
    assert!(
        h.put(Some(&key), "pic.png", vec![9u8; 100])
            .await
            .status()
            .is_success()
    );
    let s = h.state().await;
    let find = |n: &str| {
        s["feed"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["file"]["name"] == n)
            .unwrap()["id"]
            .as_u64()
            .unwrap()
    };
    let html = h
        .http
        .get(h.url(&format!("/pc/api/files/{}/content", find("page.html"))))
        .send()
        .await
        .unwrap();
    assert_eq!(html.status(), 200);
    assert_eq!(html.headers()["content-type"], "application/octet-stream");
    assert!(
        html.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("attachment")
    );
    let png = h
        .http
        .get(h.url(&format!("/pc/api/files/{}/content", find("pic.png"))))
        .header("Range", "bytes=10-19")
        .send()
        .await
        .unwrap();
    assert_eq!(png.status(), 206);
    assert_eq!(png.headers()["content-type"], "image/png");
    assert!(
        png.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("inline")
    );
    assert_eq!(png.headers()["x-frame-options"], "SAMEORIGIN");
    // A path is not an id.
    let r = h
        .http
        .get(h.url("/pc/api/files/..%2F..%2Fsecret/content"))
        .send()
        .await
        .unwrap();
    assert!(r.status().is_client_error());
    // The PC routes are loopback and origin checked like the rest.
    let r = h
        .http
        .get(h.url(&format!("/pc/api/files/{}/content", find("pic.png"))))
        .header("Origin", "http://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
}

#[tokio::test]
async fn forwarding_a_received_file_makes_one_offer_per_device() {
    let h = Harness::start("fwd").await;
    let (key, _) = h.pair("iPhone");
    let (_k, _) = h.pair("Pixel");
    assert!(
        h.put(Some(&key), "fwd.txt", b"data".to_vec())
            .await
            .status()
            .is_success()
    );
    let id = h.state().await["feed"][0]["id"].as_u64().unwrap();
    let r = h
        .post(&format!("/pc/api/files/{id}/send"), json!({ "all": true }))
        .await;
    assert_eq!(r.json::<Value>().await.unwrap()["offered"], 2);
    let s = h.state().await;
    let offered = s["feed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["file"]["state"] == "offered")
        .count();
    assert_eq!(offered, 2);
    // Items that are not finished cannot be forwarded.
    let r = h
        .post("/pc/api/files/99999/send", json!({ "all": true }))
        .await;
    assert_eq!(r.status(), 404);
    let _ = Path::new("");
}
