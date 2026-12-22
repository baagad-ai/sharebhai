use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use phone_share::core::{Config, Core, now_ms};
use phone_share::firewall::{Current, Network};
use phone_share::server::{self, LanError};
use phone_share::store::Store;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

const LAN: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

struct Rig {
    core: Arc<Core>,
    port: u16,
    http: reqwest::Client,
}

async fn rig(tag: &str) -> Rig {
    let dir = std::env::temp_dir().join(format!(
        "sharebhai-{tag}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let probe = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = probe.local_addr().unwrap().port();
    let cfg = Config {
        clipboard: false,
        ..Config::default()
    };
    let core = Arc::new(
        Core::new(cfg, port, Some(LAN)).with_store(Store::open(&dir.join("history.db")).unwrap()),
    );
    tokio::spawn(server::serve(probe, core.clone()));
    Rig {
        core,
        port,
        http: reqwest::Client::new(),
    }
}

impl Rig {
    async fn open_public(&self) {
        server::open_lan_bound(
            self.core.clone(),
            true,
            Network::Public,
            Some("net-a"),
            true,
        )
        .await
        .unwrap();
    }

    fn loopback(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    async fn pair_phone(&self) -> String {
        let state: Value = self
            .http
            .get(self.loopback("/pc/api/state"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let token = state["pairUrl"]
            .as_str()
            .unwrap()
            .split("#t=")
            .nth(1)
            .unwrap()
            .to_string();
        let j: Value = self
            .http
            .post(self.loopback("/api/pair"))
            .json(&json!({ "token": token, "deviceName": "Pixel" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let id = j["requestId"].as_str().unwrap().to_string();
        let ok = self
            .http
            .post(self.loopback(&format!("/pc/api/pairing/{id}/approve")))
            .header("X-PS", "1")
            .send()
            .await
            .unwrap();
        assert_eq!(ok.status(), 204);
        for _ in 0..40 {
            let p: Value = self
                .http
                .get(self.loopback(&format!("/api/pair/{id}")))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            if let Some(t) = p["sessionToken"].as_str() {
                return t.to_string();
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no session token");
    }

    async fn phone_socket(&self, host: &str, session: &str) -> Socket {
        let (mut ws, _) = connect_async(format!("ws://{host}:{}/api/ws", self.port))
            .await
            .unwrap();
        ws.send(Message::text(
            json!({"type": "auth", "token": session}).to_string(),
        ))
        .await
        .unwrap();
        loop {
            if let Message::Text(t) = ws.next().await.unwrap().unwrap()
                && serde_json::from_str::<Value>(&t).unwrap()["type"] == "history"
            {
                return ws;
            }
        }
    }
}

type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

async fn ended(ws: &mut Socket) -> bool {
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            match ws.next().await {
                None | Some(Err(_)) | Some(Ok(Message::Close(_))) => return,
                Some(Ok(_)) => {}
            }
        }
    })
    .await
    .is_ok()
}

async fn alive(ws: &mut Socket) -> bool {
    ws.send(Message::Ping(vec![7].into())).await.is_ok()
        && tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let Some(Ok(Message::Pong(_))) = ws.next().await {
                    return;
                }
            }
        })
        .await
        .is_ok()
}

async fn idle_connection_ended(mut tcp: TcpStream) -> bool {
    let mut buf = [0u8; 8];
    matches!(
        tokio::time::timeout(Duration::from_secs(3), tcp.read(&mut buf)).await,
        Ok(Ok(0)) | Ok(Err(_))
    )
}

#[tokio::test]
async fn opening_with_a_bound_address_listens_and_closing_stops_it() {
    let r = rig("bound").await;
    r.open_public().await;
    assert!(r.core.lan_open() && r.core.lan_bound());
    let lan = SocketAddr::from((LAN, r.port));
    assert!(TcpStream::connect(lan).await.is_ok());
    r.core.close_lan(None);
    let mut refused = false;
    for _ in 0..40 {
        if TcpStream::connect(lan).await.is_err() {
            refused = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(refused, "the LAN address still answers after close");
    assert!(!r.core.lan_open());
}

#[tokio::test]
async fn closing_ends_lan_sockets_and_idle_connections_but_keeps_loopback() {
    let r = rig("live").await;
    r.open_public().await;
    let session = r.pair_phone().await;
    let mut lan_ws = r.phone_socket("127.0.0.2", &session).await;
    let mut local_ws = r.phone_socket("127.0.0.1", &session).await;
    let idle = TcpStream::connect(SocketAddr::from((LAN, r.port)))
        .await
        .unwrap();

    server::forget_public(&r.core.clone()).await.unwrap();

    assert!(
        ended(&mut lan_ws).await,
        "the phone socket on the LAN address stayed open"
    );
    assert!(
        idle_connection_ended(idle).await,
        "an idle LAN connection stayed open"
    );
    assert!(alive(&mut local_ws).await, "the loopback socket was closed");
}

#[tokio::test]
async fn a_connection_taken_after_the_close_is_told_to_end_at_once() {
    let r = rig("late").await;
    r.open_public().await;
    r.core.close_lan(None);
    let mut late = r.core.lan_conn();
    assert!(
        tokio::time::timeout(Duration::from_millis(500), late.closed())
            .await
            .is_ok(),
        "a socket accepted while the LAN closes would stay open for good"
    );
}

#[tokio::test]
async fn a_new_unremembered_public_network_closes_the_address_and_leaves_loopback() {
    let r = rig("recheck").await;
    r.open_public().await;
    let session = r.pair_phone().await;
    let mut lan_ws = r.phone_socket("127.0.0.2", &session).await;
    let mut local_ws = r.phone_socket("127.0.0.1", &session).await;

    let same = Current {
        network: Network::Public,
        id: Some("net-a".into()),
    };
    assert!(!server::recheck_lan(&r.core, &same).await);
    assert!(r.core.lan_open());

    let moved = Current {
        network: Network::Public,
        id: Some("net-b".into()),
    };
    assert!(server::recheck_lan(&r.core, &moved).await);
    assert!(!r.core.lan_open());
    assert_eq!(r.core.snapshot()["lan"]["open"], false);
    assert!(ended(&mut lan_ws).await);
    assert!(alive(&mut local_ws).await);

    let err = server::open_lan_bound(r.core.clone(), false, Network::Public, Some("net-b"), true)
        .await
        .unwrap_err();
    assert!(matches!(err, LanError::Public));
}

#[tokio::test]
async fn private_and_remembered_networks_stay_open_on_recheck() {
    let r = rig("recheck-ok").await;
    r.open_public().await;
    let private = Current {
        network: Network::Private,
        id: None,
    };
    assert!(!server::recheck_lan(&r.core, &private).await);
    assert!(r.core.lan_open());
    assert_eq!(r.core.snapshot()["lan"]["public"], false);
}

#[tokio::test]
async fn forget_waits_for_an_open_in_flight_and_then_wins() {
    let r = rig("race").await;
    let held = r.core.lan_gate().lock().await;
    let core = r.core.clone();
    let open = tokio::spawn(async move {
        server::open_lan_bound(core, true, Network::Public, Some("net-a"), true).await
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let core = r.core.clone();
    let forget = tokio::spawn(async move { server::forget_public(&core).await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        !forget.is_finished(),
        "forget ran while an open held the lock"
    );
    assert!(
        !open.is_finished(),
        "open ran while another change held the lock"
    );
    drop(held);
    open.await.unwrap().unwrap();
    forget.await.unwrap().unwrap();
    assert!(!r.core.lan_open());
    assert!(!r.core.public_remembered("net-a"));
}

#[tokio::test]
async fn forget_reports_a_failed_save_and_changes_nothing() {
    let dir = std::env::temp_dir().join(format!(
        "sharebhai-failsave-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("history.db");
    let cfg = Config {
        clipboard: false,
        ..Config::default()
    };
    let core = Arc::new(Core::new(cfg, 0, Some(LAN)).with_store(Store::open(&db).unwrap()));
    server::open_lan_bound(core.clone(), true, Network::Public, Some("net-a"), false)
        .await
        .unwrap();
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute("DROP TABLE settings", [])
        .unwrap();
    let err = server::forget_public(&core).await.unwrap_err();
    assert!(err.contains("Try again"), "{err}");
    assert!(core.lan_open());
    assert!(core.public_remembered("net-a"));
}
