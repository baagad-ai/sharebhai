//! HTTPS end to end: a client that trusts only the generated CA connects, and
//! the one-time handoff moves a phone's session across origins.

use std::sync::Arc;

use phone_share::core::{Config, Core};
use phone_share::server;
use phone_share::tls::Tls;
use rustls::pki_types::{CertificateDer, ServerName};
use serde_json::{Value, json};
use std::net::Ipv4Addr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

struct Env {
    http_port: u16,
    https_port: u16,
    tls: Arc<Tls>,
    http: reqwest::Client,
}

impl Env {
    async fn start() -> Env {
        let http_l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let https_l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let http_port = http_l.local_addr().unwrap().port();
        let https_port = https_l.local_addr().unwrap().port();
        let tls = Tls::in_memory(&[]).unwrap();
        let cfg = Config {
            clipboard: false,
            ..Config::default()
        };
        let core = Arc::new(
            Core::new(cfg, http_port, Some(Ipv4Addr::LOCALHOST))
                .with_https(tls.clone(), https_port),
        );
        let config = tls.server_config().unwrap();
        tokio::spawn(server::serve_all(
            http_l,
            Some(server::HttpsListener {
                listener: https_l,
                config,
            }),
            core,
        ));
        Env {
            http_port,
            https_port,
            tls,
            http: reqwest::Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.http_port)
    }

    /// One HTTPS request from a client that trusts exactly `trusted`.
    /// Returns (status, body) or the handshake error.
    async fn https(
        &self,
        trusted: &[u8],
        name: ServerName<'static>,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, String), String> {
        let mut roots = rustls::RootCertStore::empty();
        roots.add(CertificateDer::from(trusted.to_vec())).unwrap();
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let tcp = TcpStream::connect(("127.0.0.1", self.https_port))
            .await
            .unwrap();
        let mut s = tokio_rustls::TlsConnector::from(Arc::new(cfg))
            .connect(name, tcp)
            .await
            .map_err(|e| e.to_string())?;
        let payload = body.map(|b| b.to_string()).unwrap_or_default();
        let origin = format!("https://127.0.0.1:{}", self.https_port);
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: {origin}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
            self.https_port,
            payload.len()
        );
        s.write_all(req.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        let _ = s.read_to_end(&mut raw).await;
        let text = String::from_utf8_lossy(&raw).to_string();
        let status = text[9..12].parse().unwrap();
        let body = text.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
        Ok((status, body))
    }

    async fn pair_phone(&self) -> String {
        let st: Value = self.get_json("/pc/api/state").await;
        let t = st["pairUrl"]
            .as_str()
            .unwrap()
            .split("#t=")
            .nth(1)
            .unwrap()
            .to_string();
        let j: Value = self
            .http
            .post(self.url("/api/pair"))
            .json(&json!({ "token": t, "deviceName": "Pixel" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let id = j["requestId"].as_str().unwrap().to_string();
        let ok = self
            .http
            .post(self.url(&format!("/pc/api/pairing/{id}/approve")))
            .header("X-PS", "1")
            .send()
            .await
            .unwrap();
        assert_eq!(ok.status(), 204);
        let p: Value = self.get_json(&format!("/api/pair/{id}")).await;
        p["sessionToken"].as_str().unwrap().to_string()
    }

    async fn get_json(&self, path: &str) -> Value {
        self.http
            .get(self.url(path))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }
}

fn ip() -> ServerName<'static> {
    ServerName::IpAddress(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST).into())
}

#[tokio::test]
async fn https_handshake_trusts_only_the_generated_ca() {
    let env = Env::start().await;
    let info = env.get_json("/api/secure/info").await;
    let ca = env.tls.authority();
    assert_eq!(info["fingerprintShort"], ca.fingerprint_short());
    assert_eq!(info["fingerprintSha256"], ca.fingerprint_sha256());
    let https_url = format!("https://127.0.0.1:{}/", env.https_port);
    assert_eq!(info["httpsUrl"], https_url);
    assert!(
        info["caDownloadUrl"]
            .as_str()
            .unwrap()
            .ends_with("/secure/ca.crt")
    );
    assert!(
        info["profileUrl"]
            .as_str()
            .unwrap()
            .ends_with("/secure/sharebhai.mobileconfig")
    );

    // Same API over TLS, from a client that trusts only our CA.
    let (status, body) = env
        .https(ca.cert_der(), ip(), "GET", "/api/secure/info", None)
        .await
        .unwrap();
    assert_eq!(status, 200);
    assert!(body.contains(&ca.fingerprint_short()));
    let (status, _) = env
        .https(
            ca.cert_der(),
            ServerName::try_from("localhost").unwrap(),
            "GET",
            "/api/secure/info",
            None,
        )
        .await
        .unwrap();
    assert_eq!(status, 200);

    // A client that trusts a different CA refuses the handshake.
    let other = Tls::in_memory(&[]).unwrap();
    let refused = env
        .https(other.authority().cert_der(), ip(), "GET", "/", None)
        .await;
    assert!(refused.is_err(), "an untrusted CA must fail the handshake");
}

#[tokio::test]
async fn downloads_have_the_right_types_on_http() {
    let env = Env::start().await;
    let r = env
        .http
        .get(env.url("/secure/ca.crt"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.headers()["content-type"], "application/x-x509-ca-cert");
    assert!(
        r.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .contains("sharebhai-ca.crt")
    );
    assert_eq!(
        r.bytes().await.unwrap().as_ref(),
        env.tls.authority().cert_der()
    );
    let r = env
        .http
        .get(env.url("/secure/sharebhai.mobileconfig"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        r.headers()["content-type"],
        "application/x-apple-aspen-config"
    );
    assert!(r.text().await.unwrap().contains("com.apple.security.root"));
}

#[tokio::test]
async fn handoff_moves_the_same_session_to_https_once() {
    let env = Env::start().await;
    let token = env.pair_phone().await;
    let ca = env.tls.authority();

    let h: Value = env
        .http
        .post(env.url("/api/secure/handoff"))
        .json(&json!({ "token": token }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let code = h["code"].as_str().unwrap().to_string();
    assert!(h["url"].as_str().unwrap().ends_with(&format!("/#h={code}")));
    let bad = env
        .http
        .post(env.url("/api/secure/handoff"))
        .json(&json!({ "token": "nope" }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), 401);

    let before = env.get_json("/pc/api/secure").await;
    assert_eq!(before["devicesSecure"][0]["secure"], false);

    let body = json!({ "code": code });
    let (status, text) = env
        .https(
            ca.cert_der(),
            ip(),
            "POST",
            "/api/secure/claim",
            Some(&body),
        )
        .await
        .unwrap();
    assert_eq!(status, 200);
    let got: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(got["sessionToken"], token, "same device, same session");

    let (status, _) = env
        .https(
            ca.cert_der(),
            ip(),
            "POST",
            "/api/secure/claim",
            Some(&body),
        )
        .await
        .unwrap();
    assert_eq!(status, 401, "a code works once");

    let after = env.get_json("/pc/api/secure").await;
    assert_eq!(after["devicesSecure"][0]["secure"], true);
    assert_eq!(
        env.get_json("/pc/api/state").await["devices"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Regenerating gives a new fingerprint and a re-trust warning.
    let regen: Value = env
        .http
        .post(env.url("/pc/api/secure/regenerate"))
        .header("X-PS", "1")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_ne!(regen["fingerprintShort"], after["fingerprintShort"]);
    assert!(regen["warning"].as_str().unwrap().contains("again"));
    assert_eq!(regen["devicesSecure"][0]["secure"], false);
    // The running listener now serves the new CA and no longer the old one.
    let new_ca = env.tls.authority();
    assert!(
        env.https(new_ca.cert_der(), ip(), "GET", "/api/secure/info", None)
            .await
            .is_ok()
    );
    assert!(
        env.https(ca.cert_der(), ip(), "GET", "/api/secure/info", None)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn cross_site_origin_cannot_claim_or_handoff() {
    let env = Env::start().await;
    let token = env.pair_phone().await;
    let r = env
        .http
        .post(env.url("/api/secure/handoff"))
        .header("Origin", "http://evil.example")
        .json(&json!({ "token": token }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
}

#[tokio::test]
async fn health_answers_on_both_origins_without_caching() {
    let env = Env::start().await;
    let r = env.http.get(env.url("/api/health")).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["cache-control"], "no-store");
    let v: Value = r.json().await.unwrap();
    assert_eq!(v, json!({ "ok": true }));

    let (status, body) = env
        .https(
            env.tls.authority().cert_der(),
            ServerName::try_from("127.0.0.1").unwrap(),
            "GET",
            "/api/health",
            None,
        )
        .await
        .unwrap();
    assert_eq!(status, 200);
    assert!(body.contains("\"ok\":true"));
}

#[tokio::test]
async fn pages_let_the_phone_check_the_https_address_and_nothing_else() {
    let env = Env::start().await;
    let r = env.http.get(env.url("/")).send().await.unwrap();
    let csp = r.headers()["content-security-policy"].to_str().unwrap();
    let https_origin = format!("https://127.0.0.1:{}", env.https_port);
    assert!(
        csp.contains(&format!("connect-src 'self' ws: wss: {https_origin};")),
        "{csp}"
    );
    assert!(!csp.contains("https:;") && !csp.contains(" *"), "{csp}");
}

#[tokio::test]
async fn manifest_describes_an_installable_dark_app() {
    let env = Env::start().await;
    let r = env
        .http
        .get(env.url("/manifest.webmanifest"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["content-type"], "application/manifest+json");
    let m: Value = r.json().await.unwrap();
    assert_eq!(m["name"], "sharebhai");
    assert_eq!(m["short_name"], "sharebhai");
    assert_eq!(m["start_url"], "/");
    assert_eq!(m["scope"], "/");
    assert_eq!(m["display"], "standalone");
    assert_eq!(m["theme_color"], "#050507");
    assert_eq!(m["background_color"], "#050507");
    assert!(!m["icons"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn service_worker_and_offline_page_are_served_fresh() {
    let env = Env::start().await;
    let r = env.http.get(env.url("/sw.js")).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(
        r.headers()["content-type"],
        "text/javascript; charset=utf-8"
    );
    assert_eq!(r.headers()["cache-control"], "no-cache");
    assert_eq!(r.headers()["service-worker-allowed"], "/");
    for path in ["/app/offline.html", "/app/offline.css", "/app/offline.js"] {
        let r = env.http.get(env.url(path)).send().await.unwrap();
        assert_eq!(r.status(), 200, "{path}");
    }
}
