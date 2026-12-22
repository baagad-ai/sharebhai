//! The embedded web files: gzip when asked, a validator on every response,
//! and a 304 when the browser already has the bytes.

use std::sync::Arc;

use phone_share::core::{Config, Core};
use phone_share::{net, server};
use reqwest::header;

async fn start() -> String {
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
    format!("http://127.0.0.1:{port}")
}

async fn first_asset(base: &str, http: &reqwest::Client) -> String {
    let page = http
        .get(format!("{base}/"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    let at = page.find("/assets/").unwrap();
    let end = page[at..].find('"').unwrap() + at;
    page[at..end].to_string()
}

#[tokio::test]
async fn pages_are_gzipped_only_for_clients_that_accept_it() {
    let base = start().await;
    let http = reqwest::Client::new();
    let plain = http.get(format!("{base}/")).send().await.unwrap();
    assert!(plain.headers().get(header::CONTENT_ENCODING).is_none());
    assert_eq!(plain.headers()[header::VARY], "Accept-Encoding");
    let plain_len = plain.bytes().await.unwrap().len();

    let zipped = http
        .get(format!("{base}/"))
        .header(header::ACCEPT_ENCODING, "br, gzip;q=0.8")
        .send()
        .await
        .unwrap();
    assert_eq!(zipped.headers()[header::CONTENT_ENCODING], "gzip");
    assert_eq!(zipped.headers()[header::VARY], "Accept-Encoding");
    assert_eq!(zipped.headers()[header::CACHE_CONTROL], "no-cache");
    assert!(
        zipped.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .contains("default-src 'self'")
    );
    assert!(zipped.bytes().await.unwrap().len() < plain_len);

    let refused = http
        .get(format!("{base}/"))
        .header(header::ACCEPT_ENCODING, "gzip;q=0")
        .send()
        .await
        .unwrap();
    assert!(refused.headers().get(header::CONTENT_ENCODING).is_none());
}

#[tokio::test]
async fn a_repeat_request_with_the_validator_gets_a_304() {
    let base = start().await;
    let http = reqwest::Client::new();
    let path = first_asset(&base, &http).await;
    let url = format!("{base}{path}");
    let first = http
        .get(&url)
        .header(header::ACCEPT_ENCODING, "gzip")
        .send()
        .await
        .unwrap();
    assert_eq!(
        first.headers()[header::CACHE_CONTROL],
        "public, max-age=31536000, immutable"
    );
    let etag = first.headers()[header::ETAG].clone();
    let again = http
        .get(&url)
        .header(header::ACCEPT_ENCODING, "gzip")
        .header(header::IF_NONE_MATCH, etag.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(again.status(), 304);
    assert_eq!(again.headers()[header::ETAG], etag);
    assert!(again.bytes().await.unwrap().is_empty());

    let identity = http
        .get(&url)
        .header(header::IF_NONE_MATCH, etag)
        .send()
        .await
        .unwrap();
    assert_eq!(
        identity.status(),
        200,
        "a gzip validator must not match the plain body"
    );
}
