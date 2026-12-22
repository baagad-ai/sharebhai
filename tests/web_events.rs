//! The page that hosts the panel, setup, tour and Quick look tells the shell
//! when it is ready, when it wants to leave and when the island wants a
//! surface opened. Only the PC itself may say so.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::connect_info::ConnectInfo;
use phone_share::core::{Config, Core};
use phone_share::island::view::{LeaveTo, WebSurface};
use phone_share::island::web::WebEvent;
use phone_share::server;
use tower::ServiceExt;

fn core_with_sink() -> (Arc<Core>, Arc<Mutex<Vec<WebEvent>>>) {
    let core = Arc::new(Core::new(
        Config {
            clipboard: false,
            ..Config::default()
        },
        8787,
        None,
    ));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    core.set_web_sink(Box::new(move |e| sink.lock().unwrap().push(e)));
    (core, seen)
}

async fn post(
    core: &Arc<Core>,
    peer: &str,
    path: &str,
    body: &str,
    with_header: bool,
) -> axum::http::StatusCode {
    let mut builder = axum::http::Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "127.0.0.1:8787")
        .header("content-type", "application/json");
    if with_header {
        builder = builder.header("x-ps", "1");
    }
    let mut req = builder.body(Body::from(body.to_string())).unwrap();
    let peer: SocketAddr = peer.parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(peer));
    server::router(core.clone())
        .oneshot(req)
        .await
        .unwrap()
        .status()
}

const LOOPBACK: &str = "127.0.0.1:51000";
const LAN: &str = "192.168.1.50:51000";
const ROUTE: &str = "/pc/api/island/web";

#[tokio::test]
async fn the_pages_events_reach_the_shell() {
    let (core, seen) = core_with_sink();
    let ok = axum::http::StatusCode::NO_CONTENT;
    assert_eq!(
        post(&core, LOOPBACK, ROUTE, r#"{"event":"ready"}"#, true).await,
        ok
    );
    assert_eq!(
        post(
            &core,
            LOOPBACK,
            ROUTE,
            r#"{"event":"leave","to":"strip"}"#,
            true
        )
        .await,
        ok
    );
    assert_eq!(
        post(
            &core,
            LOOPBACK,
            ROUTE,
            r#"{"event":"leave","to":"rest"}"#,
            true
        )
        .await,
        ok
    );
    assert_eq!(
        post(
            &core,
            LOOPBACK,
            ROUTE,
            r#"{"event":"open","surface":{"kind":"look","itemId":7}}"#,
            true
        )
        .await,
        ok
    );
    assert_eq!(
        post(
            &core,
            LOOPBACK,
            ROUTE,
            r#"{"event":"open","surface":{"kind":"addPhone"}}"#,
            true
        )
        .await,
        ok
    );
    assert_eq!(
        *seen.lock().unwrap(),
        vec![
            WebEvent::Ready,
            WebEvent::Leave(LeaveTo::Strip),
            WebEvent::Leave(LeaveTo::Rest),
            WebEvent::Open(WebSurface::Look { item_id: 7 }),
            WebEvent::Open(WebSurface::AddPhone),
        ]
    );
}

#[tokio::test]
async fn a_phone_or_lan_request_is_refused_and_says_nothing_to_the_shell() {
    let (core, seen) = core_with_sink();
    let forbidden = axum::http::StatusCode::FORBIDDEN;
    assert_eq!(
        post(&core, LAN, ROUTE, r#"{"event":"ready"}"#, true).await,
        forbidden
    );
    assert_eq!(
        post(
            &core,
            LAN,
            ROUTE,
            r#"{"event":"open","surface":{"kind":"panel"}}"#,
            true
        )
        .await,
        forbidden
    );
    assert_eq!(
        post(&core, LOOPBACK, ROUTE, r#"{"event":"ready"}"#, false).await,
        forbidden
    );
    assert!(seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn nonsense_is_refused() {
    let (core, seen) = core_with_sink();
    let bad = axum::http::StatusCode::UNPROCESSABLE_ENTITY;
    for body in [
        r#"{"event":"explode"}"#,
        r#"{"event":"leave","to":"moon"}"#,
        r#"{"event":"open","surface":{"kind":"look"}}"#,
        "{}",
    ] {
        let status = post(&core, LOOPBACK, ROUTE, body, true).await;
        assert!(
            status == bad || status == axum::http::StatusCode::BAD_REQUEST,
            "{body}: {status}"
        );
    }
    assert!(seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_web_page_reports_its_own_shape_apart_from_the_islands() {
    let (core, _) = core_with_sink();
    let shape = r#"{"x":10.0,"y":10.0,"w":600.0,"h":400.0,"mode":"panel"}"#;
    assert_eq!(
        post(
            &core,
            LOOPBACK,
            "/pc/api/island/shape?host=web",
            shape,
            true
        )
        .await,
        axum::http::StatusCode::NO_CONTENT
    );
    assert_eq!(core.web_shape().w, 600.0);
    assert_eq!(core.island_shape().w, 0.0);
}
