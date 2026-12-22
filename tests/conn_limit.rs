//! The server holds a bounded number of sockets, so idle or hostile clients
//! cannot make it grow without limit.

use std::sync::Arc;
use std::time::Duration;

use phone_share::core::{Config, Core};
use phone_share::{net, server};
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

#[tokio::test]
async fn sockets_past_the_cap_are_closed_and_a_free_slot_is_reused() {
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
    tokio::spawn(server::serve(listener, core));

    let mut idle = Vec::new();
    for _ in 0..server::MAX_CONNECTIONS {
        idle.push(TcpStream::connect(("127.0.0.1", port)).await.unwrap());
    }
    tokio::time::sleep(Duration::from_millis(300)).await;

    let mut extra = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let mut buf = [0u8; 16];
    let n = tokio::time::timeout(Duration::from_secs(5), extra.read(&mut buf))
        .await
        .expect("the server should close a socket past the cap")
        .unwrap_or(0);
    assert_eq!(n, 0);

    idle.pop();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let res = reqwest::Client::new()
        .get(format!("http://127.0.0.1:{port}/api/health"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
}
