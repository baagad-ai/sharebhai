//! A burst of changes reaches the PC page as one fresh snapshot, not one per change.

use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use phone_share::core::{Config, Core};
use phone_share::{net, server};
use serde_json::Value;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

#[tokio::test]
async fn twenty_changes_in_a_row_send_one_snapshot() {
    let listener = net::bind_loopback(0..=0).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let core = Arc::new(Core::new(
        Config {
            clipboard: false,
            ..Config::default()
        },
        port,
        None,
    ));
    tokio::spawn(server::serve(listener, core.clone()));

    let mut req = format!("ws://127.0.0.1:{port}/pc/api/ws")
        .into_client_request()
        .unwrap();
    req.headers_mut().insert(
        "Origin",
        format!("http://127.0.0.1:{port}").parse().unwrap(),
    );
    let (mut pc, _) = connect_async(req).await.unwrap();
    pc.next().await.unwrap().unwrap();

    for i in 0..20 {
        core.pc_text(format!("burst {i}")).unwrap();
    }

    let mut states = Vec::new();
    while let Ok(Some(Ok(msg))) = tokio::time::timeout(Duration::from_millis(600), pc.next()).await
    {
        let v: Value = serde_json::from_str(msg.to_text().unwrap()).unwrap();
        if v["type"] == "state" {
            states.push(v);
        }
    }
    assert_eq!(states.len(), 1, "one snapshot for the whole burst");
    assert_eq!(states[0]["state"]["feed"].as_array().unwrap().len(), 20);
}
