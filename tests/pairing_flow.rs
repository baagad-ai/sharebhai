//! End to end: pair a fake phone, approve it from the PC API, exchange text.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use phone_share::core::{Config, Core};
use phone_share::{net, server};
use serde_json::{Value, json};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

struct Harness {
    port: u16,
    http: reqwest::Client,
}

impl Harness {
    async fn start() -> Harness {
        let listener = net::bind_loopback(0..=0).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        // Real clipboard stays untouched in tests.
        let cfg = Config {
            clipboard: false,
            ..Config::default()
        };
        let core = Arc::new(Core::new(cfg, port, None));
        tokio::spawn(server::serve(listener, core));
        Harness {
            port,
            http: reqwest::Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    async fn pc_get(&self, path: &str) -> reqwest::Response {
        self.http.get(self.url(path)).send().await.unwrap()
    }

    fn pc_post(&self, path: &str) -> reqwest::RequestBuilder {
        self.http.post(self.url(path)).header("X-PS", "1")
    }

    async fn state(&self) -> Value {
        self.pc_get("/pc/api/state").await.json().await.unwrap()
    }

    async fn token(&self) -> String {
        let s = self.state().await;
        s["pairUrl"]
            .as_str()
            .unwrap()
            .split("#t=")
            .nth(1)
            .unwrap()
            .to_string()
    }

    /// Pair and approve a phone, returning its session token.
    async fn pair_phone(&self, name: &str) -> String {
        let r = self
            .http
            .post(self.url("/api/pair"))
            .json(&json!({ "token": self.token().await, "deviceName": name }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        let j: Value = r.json().await.unwrap();
        let id = j["requestId"].as_str().unwrap().to_string();
        assert_eq!(j["code"].as_str().unwrap().len(), 4);

        let poll: Value = self
            .http
            .get(self.url(&format!("/api/pair/{id}")))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(poll["state"], "pending");
        assert!(poll.get("sessionToken").is_none());

        let st = self.state().await;
        assert_eq!(st["pending"][0]["deviceName"], name);
        let ok = self
            .pc_post(&format!("/pc/api/pairing/{id}/approve"))
            .send()
            .await
            .unwrap();
        assert_eq!(ok.status(), 204);

        let mut tok = None;
        for _ in 0..20 {
            let p: Value = self
                .http
                .get(self.url(&format!("/api/pair/{id}")))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            assert_eq!(p["state"], "approved");
            if let Some(t) = p["sessionToken"].as_str() {
                tok = Some(t.to_string());
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let tok = tok.expect("session token delivered");
        // delivered exactly once
        let again: Value = self
            .http
            .get(self.url(&format!("/api/pair/{id}")))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(again.get("sessionToken").is_none());
        tok
    }
}

async fn next_json<S>(ws: &mut S) -> Value
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        let m = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("timed out waiting for a message")
            .expect("socket closed")
            .unwrap();
        if let Message::Text(t) = m {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

#[tokio::test]
async fn serves_embedded_pages_and_404s_unknown_assets() {
    let h = Harness::start().await;
    let page = h.pc_get("/").await;
    assert_eq!(page.status(), 200);
    let ct = page.headers()["content-type"].to_str().unwrap().to_string();
    assert!(ct.starts_with("text/html"), "{ct}");
    assert_eq!(page.headers()["cache-control"], "no-cache");
    let island = h.pc_get("/island").await;
    assert_eq!(island.status(), 200);
    let classic = h.pc_get("/pc").await;
    assert_eq!(classic.status(), 404, "the classic window is retired");
    let missing = h.pc_get("/assets/does-not-exist").await;
    assert_eq!(missing.status(), 404);
    assert!(missing.text().await.unwrap().is_empty());
}

#[tokio::test]
async fn serves_the_brand_icons_the_phone_asks_for() {
    let h = Harness::start().await;
    for (path, kind) in [
        ("/favicon.svg", "image/svg+xml"),
        ("/favicon.ico", "image/x-icon"),
        ("/apple-touch-icon.png", "image/png"),
    ] {
        let r = h.pc_get(path).await;
        assert_eq!(r.status(), 200, "{path}");
        assert_eq!(r.headers()["content-type"], kind, "{path}");
        assert!(!r.bytes().await.unwrap().is_empty(), "{path}");
    }
}

#[tokio::test]
async fn phone_pairs_and_exchanges_text() {
    let h = Harness::start().await;

    // Phone page is served.
    let page = h.pc_get("/").await;
    assert_eq!(page.status(), 200);
    assert!(!page.text().await.unwrap().is_empty());

    // Bad token is refused.
    let bad = h
        .http
        .post(h.url("/api/pair"))
        .json(&json!({ "token": "nope", "deviceName": "x" }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), 401);

    let used_token = h.token().await;
    let session = h.pair_phone("Test phone").await;

    // The used token cannot be used again.
    let reuse = h
        .http
        .post(h.url("/api/pair"))
        .json(&json!({ "token": used_token, "deviceName": "again" }))
        .send()
        .await
        .unwrap();
    assert_eq!(reuse.status(), 401);

    // A wrong session token is refused on the socket.
    let (mut wrong, _) = connect_async(format!("ws://127.0.0.1:{}/api/ws", h.port))
        .await
        .unwrap();
    wrong
        .send(Message::text(
            json!({"type": "auth", "token": "wrong"}).to_string(),
        ))
        .await
        .unwrap();
    loop {
        match tokio::time::timeout(Duration::from_secs(5), wrong.next())
            .await
            .unwrap()
        {
            Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
            Some(Ok(Message::Text(t))) => panic!("unexpected message: {t}"),
            Some(Ok(_)) => {}
        }
    }

    // Phone socket: auth, ready, text to PC.
    let (mut ws, _) = connect_async(format!("ws://127.0.0.1:{}/api/ws", h.port))
        .await
        .unwrap();
    ws.send(Message::text(
        json!({"type": "auth", "token": session}).to_string(),
    ))
    .await
    .unwrap();
    let ready = next_json(&mut ws).await;
    assert_eq!(ready["type"], "ready");
    assert_eq!(ready["device"]["name"], "Test phone");
    assert_eq!(next_json(&mut ws).await["type"], "history");

    ws.send(Message::text(
        json!({"type": "text", "text": "hello from phone <b>x</b>"}).to_string(),
    ))
    .await
    .unwrap();
    let echoed = next_json(&mut ws).await;
    assert_eq!(echoed["type"], "item");
    assert_eq!(echoed["item"]["direction"], "phone->pc");

    let st = h.state().await;
    let feed = st["feed"].as_array().unwrap();
    assert_eq!(feed.len(), 1);
    assert_eq!(feed[0]["text"], "hello from phone <b>x</b>");
    assert_eq!(feed[0]["fromDevice"], "Test phone");
    assert_eq!(st["devices"].as_array().unwrap().len(), 1);
    assert!(
        !st.to_string().contains(&session),
        "state must not leak tokens"
    );

    // PC -> phone.
    let sent = h
        .pc_post("/pc/api/text")
        .json(&json!({ "text": "hello from PC" }))
        .send()
        .await
        .unwrap();
    assert_eq!(sent.status(), 200);
    let got = next_json(&mut ws).await;
    assert_eq!(got["item"]["text"], "hello from PC");
    assert_eq!(got["item"]["direction"], "pc->phone");

    // The phone reports what it did with the clip; the PC sees it per phone.
    let clip = got["item"]["id"].as_u64().unwrap().to_string();
    let phone_id = ready["device"]["id"].as_str().unwrap().to_string();
    assert_eq!(h.state().await["clips"][&clip][&phone_id], "waiting");
    for state in ["synced", "copied", "waiting", "bogus"] {
        ws.send(Message::text(
            json!({"type": "clip", "id": clip.parse::<u64>().unwrap(), "state": state}).to_string(),
        ))
        .await
        .unwrap();
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let st = h.state().await["clips"][&clip][&phone_id].clone();
        if st == "copied" {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "clip state stuck at {st}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // Empty text is 400, over 1 MB is 413.
    let empty = h
        .pc_post("/pc/api/text")
        .json(&json!({ "text": "" }))
        .send()
        .await
        .unwrap();
    assert_eq!(empty.status(), 400);
    let big = h
        .pc_post("/pc/api/text")
        .json(&json!({ "text": "a".repeat(1024 * 1024 + 1) }))
        .send()
        .await
        .unwrap();
    assert_eq!(big.status(), 413);

    // Revoke closes the socket and the key stops working.
    let dev_id = h.state().await["devices"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let rv = h
        .pc_post(&format!("/pc/api/devices/{dev_id}/revoke"))
        .send()
        .await
        .unwrap();
    assert_eq!(rv.status(), 204);
    loop {
        match tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("socket should close after revoke")
        {
            Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
            Some(Ok(_)) => {}
        }
    }
    assert!(h.state().await["devices"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn pc_routes_refuse_foreign_requests() {
    let h = Harness::start().await;

    // POST without X-PS.
    let r = h
        .http
        .post(h.url("/pc/api/pairing/refresh"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);

    // Foreign Origin, even with X-PS.
    let r = h
        .pc_post("/pc/api/pairing/refresh")
        .header("Origin", "http://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);

    // Own origin is fine, and refresh changes the token.
    let before = h.token().await;
    let r = h
        .pc_post("/pc/api/pairing/refresh")
        .header("Origin", format!("http://127.0.0.1:{}", h.port))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_ne!(before, h.token().await);

    // Foreign Host header (DNS rebinding).
    let r = h
        .http
        .get(h.url("/pc/api/state"))
        .header("Host", "evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);

    // PC socket needs the PC origin.
    let no_origin = connect_async(format!("ws://127.0.0.1:{}/pc/api/ws", h.port)).await;
    assert!(no_origin.is_err());
    let mut req = format!("ws://127.0.0.1:{}/pc/api/ws", h.port)
        .into_client_request()
        .unwrap();
    req.headers_mut().insert(
        "Origin",
        format!("http://127.0.0.1:{}", h.port).parse().unwrap(),
    );
    let (mut pc, _) = connect_async(req).await.unwrap();
    let first = next_json(&mut pc).await;
    assert_eq!(first["type"], "state");

    // A change is pushed without polling.
    h.pc_post("/pc/api/settings")
        .json(&json!({ "pcClipboardPush": true }))
        .send()
        .await
        .unwrap();
    let pushed = next_json(&mut pc).await;
    assert_eq!(pushed["state"]["pcClipboardPush"], true);
    assert_eq!(pushed["state"]["phoneClipboardToPc"], true);
}

#[tokio::test]
async fn pc_page_is_403_from_a_non_loopback_address() {
    // No socket: the request goes straight into the router with a peer address
    // that is on the LAN, so this needs no listener on any interface.
    use axum::body::Body;
    use axum::extract::connect_info::ConnectInfo;
    use tower::ServiceExt;

    let core = Arc::new(Core::new(
        Config {
            clipboard: false,
            ..Config::default()
        },
        8787,
        None,
    ));
    let app = server::router(core);
    let get = |path: &str| {
        let mut req = axum::http::Request::builder()
            .uri(path)
            .header("host", "127.0.0.1:8787")
            .body(Body::empty())
            .unwrap();
        let peer: SocketAddr = "192.168.1.50:51000".parse().unwrap();
        req.extensions_mut().insert(ConnectInfo(peer));
        app.clone().oneshot(req)
    };
    assert_eq!(get("/pc/api/state").await.unwrap().status(), 403);
    assert_eq!(get("/island").await.unwrap().status(), 403);
    // The phone page is open to the LAN.
    assert_eq!(get("/").await.unwrap().status(), 200);
}

#[tokio::test]
async fn island_page_icons_and_shape_report() {
    let h = Harness::start().await;
    let page = h.pc_get("/island").await;
    assert_eq!(page.status(), 200);
    assert!(
        page.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/html")
    );
    let photo = h.pc_get("/ui/media/beach-480.webp").await;
    assert_eq!(photo.status(), 200);
    assert_eq!(photo.headers()["content-type"], "image/webp");
    assert_eq!(h.pc_get("/ui/media/nope.webp").await.status(), 404);
    assert_eq!(h.pc_get("/ui/glass/text-s.webp").await.status(), 404);

    let ok = json!({ "x": 10.0, "y": 10.0, "w": 320.0, "h": 40.0, "mode": "rest" });
    let r = h
        .pc_post("/pc/api/island/shape")
        .json(&ok)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 204);
    // Nonsense is refused, and so is a request without X-PS.
    let bad = json!({ "x": 0.0, "y": 0.0, "w": -5.0, "h": 40.0, "mode": "rest" });
    let r = h
        .pc_post("/pc/api/island/shape")
        .json(&bad)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 400);
    let r = h
        .http
        .post(h.url("/pc/api/island/shape"))
        .json(&ok)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
}

async fn connect_phone(
    h: &Harness,
    session: &str,
) -> tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>> {
    let (mut ws, _) = connect_async(format!("ws://127.0.0.1:{}/api/ws", h.port))
        .await
        .unwrap();
    ws.send(Message::text(
        json!({"type": "auth", "token": session}).to_string(),
    ))
    .await
    .unwrap();
    assert_eq!(next_json(&mut ws).await["type"], "ready");
    assert_eq!(next_json(&mut ws).await["type"], "history");
    ws
}

#[tokio::test]
async fn the_pc_renames_a_phone_and_the_phone_hears_about_it() {
    let h = Harness::start().await;
    let session = h.pair_phone("Android phone").await;
    let id = h.state().await["devices"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let mut ws = connect_phone(&h, &session).await;
    let rename = format!("/pc/api/devices/{id}/rename");

    let no_header = h
        .http
        .post(h.url(&rename))
        .json(&json!({ "name": "Asha" }))
        .send()
        .await
        .unwrap();
    assert_eq!(no_header.status(), 403);
    let foreign = h
        .pc_post(&rename)
        .header("Origin", "http://evil.example")
        .json(&json!({ "name": "Asha" }))
        .send()
        .await
        .unwrap();
    assert_eq!(foreign.status(), 403);

    let ok = h
        .pc_post(&rename)
        .json(&json!({ "name": "  Asha's phone " }))
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), 200);
    let body: Value = ok.json().await.unwrap();
    assert_eq!(body["name"], "Asha's phone");
    let st = h.state().await;
    assert_eq!(st["devices"][0]["name"], "Asha's phone");
    assert_eq!(st["devices"][0]["nameAuto"], false);
    let told = next_json(&mut ws).await;
    assert_eq!(told, json!({ "type": "name", "name": "Asha's phone" }));

    for bad in ["", "   ", "\u{7}"] {
        let r = h
            .pc_post(&rename)
            .json(&json!({ "name": bad }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 400, "{bad:?}");
    }
    let missing = h
        .pc_post("/pc/api/devices/nope/rename")
        .json(&json!({ "name": "x" }))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), 404);
    assert_eq!(h.state().await["devices"][0]["name"], "Asha's phone");
}

#[tokio::test]
async fn the_pc_asks_a_connected_phone_to_secure_and_says_why_it_cannot_ask_an_away_one() {
    let h = Harness::start().await;
    let session = h.pair_phone("Android phone").await;
    let id = h.state().await["devices"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let path = format!("/pc/api/devices/{id}/secure");

    let away = h.pc_post(&path).send().await.unwrap();
    assert_eq!(away.status(), 409);
    assert_eq!(
        away.text().await.unwrap(),
        "Open sharebhai on the phone, on this Wi-Fi. Then choose Secure this phone again."
    );

    let mut ws = connect_phone(&h, &session).await;
    let no_header = h.http.post(h.url(&path)).send().await.unwrap();
    assert_eq!(no_header.status(), 403);
    let ok = h.pc_post(&path).send().await.unwrap();
    assert_eq!(ok.status(), 204);
    assert_eq!(next_json(&mut ws).await, json!({ "type": "secure" }));

    let missing = h
        .pc_post("/pc/api/devices/nope/secure")
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), 404);
}

#[tokio::test]
async fn a_phone_reports_its_model_only_while_its_name_is_automatic() {
    let h = Harness::start().await;
    let session = h.pair_phone("Android phone").await;
    let id = h.state().await["devices"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let mut ws = connect_phone(&h, &session).await;

    ws.send(Message::text(
        json!({"type": "model", "model": "Pixel 8"}).to_string(),
    ))
    .await
    .unwrap();
    assert_eq!(
        next_json(&mut ws).await,
        json!({ "type": "name", "name": "Pixel 8" })
    );
    assert_eq!(h.state().await["devices"][0]["name"], "Pixel 8");
    assert_eq!(h.state().await["devices"][0]["nameAuto"], true);

    let r = h
        .pc_post(&format!("/pc/api/devices/{id}/rename"))
        .json(&json!({ "name": "Asha" }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(next_json(&mut ws).await["name"], "Asha");

    ws.send(Message::text(
        json!({"type": "model", "model": "Pixel 9"}).to_string(),
    ))
    .await
    .unwrap();
    ws.send(Message::text(
        json!({"type": "text", "text": "ping"}).to_string(),
    ))
    .await
    .unwrap();
    assert_eq!(next_json(&mut ws).await["type"], "item");
    assert_eq!(h.state().await["devices"][0]["name"], "Asha");
}
