//! First-run state: nothing is set up, the LAN is closed until the person
//! opts in, and what they chose is remembered.

use std::sync::Arc;

use phone_share::core::{Config, Core, now_ms};
use phone_share::store::Store;
use phone_share::{net, server};
use serde_json::{Value, json};

async fn start(db: &std::path::Path) -> (Arc<Core>, u16) {
    let listener = net::bind_loopback(0..=0).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let cfg = Config {
        clipboard: false,
        ..Config::default()
    };
    let core = Arc::new(Core::new(cfg, port, None).with_store(Store::open(db).unwrap()));
    tokio::spawn(server::serve(listener, core.clone()));
    (core, port)
}

async fn state(port: u16) -> Value {
    reqwest::get(format!("http://127.0.0.1:{port}/pc/api/state"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

#[tokio::test]
async fn a_fresh_install_is_not_set_up_and_the_lan_is_closed() {
    let dir = std::env::temp_dir().join(format!(
        "sharebhai-setup-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("history.db");
    let (_core, port) = start(&db).await;
    let s = state(port).await;
    assert_eq!(s["setupDone"], false);
    assert_eq!(s["lanEnabled"], false);
    assert_eq!(s["lan"]["open"], false);
    assert_eq!(s["devices"], json!([]));

    // Finishing or skipping the setup is remembered across a restart.
    let r = reqwest::Client::new()
        .post(format!("http://127.0.0.1:{port}/pc/api/settings"))
        .header("X-PS", "1")
        .json(&json!({ "setupDone": true }))
        .send()
        .await
        .unwrap();
    assert!(r.status().is_success());
    let (_core2, port2) = start(&db).await;
    let s = state(port2).await;
    assert_eq!(s["setupDone"], true);
    assert_eq!(
        s["lanEnabled"], false,
        "skipping the setup does not open the LAN"
    );
}

#[tokio::test]
async fn the_firewall_route_answers_with_a_state_and_a_network() {
    let dir =
        std::env::temp_dir().join(format!("sharebhai-fw-{}-{}", std::process::id(), now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let (_core, port) = start(&dir.join("history.db")).await;
    let v: Value = reqwest::get(format!("http://127.0.0.1:{port}/pc/api/firewall"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(["allowed", "blocked", "pending", "unknown"].contains(&v["state"].as_str().unwrap()));
    assert!(["private", "public", "domain", "unknown"].contains(&v["network"].as_str().unwrap()));
}

#[tokio::test]
async fn the_firewall_settings_route_takes_no_arguments_and_needs_the_page_header() {
    // Only the refusals are tested: a success would open a Windows window.
    let dir =
        std::env::temp_dir().join(format!("sharebhai-fwr-{}-{}", std::process::id(), now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let (_core, port) = start(&dir.join("history.db")).await;
    let url = format!("http://127.0.0.1:{port}/pc/api/firewall/open-settings");
    let c = reqwest::Client::new();
    assert_eq!(c.post(&url).send().await.unwrap().status(), 403);
    let foreign = c
        .post(&url)
        .header("X-PS", "1")
        .header("Origin", "http://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(foreign.status(), 403);
}

#[tokio::test]
async fn the_admin_prompt_routes_need_the_page_header_and_the_old_settings_link_is_gone() {
    let dir =
        std::env::temp_dir().join(format!("sharebhai-net-{}-{}", std::process::id(), now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let (_core, port) = start(&dir.join("history.db")).await;
    let c = reqwest::Client::new();
    for path in ["/pc/api/network/make-private", "/pc/api/firewall/allow"] {
        let url = format!("http://127.0.0.1:{port}{path}");
        assert_eq!(c.post(&url).send().await.unwrap().status(), 403, "{path}");
        let foreign = c
            .post(&url)
            .header("X-PS", "1")
            .header("Origin", "http://evil.example")
            .send()
            .await
            .unwrap();
        assert_eq!(foreign.status(), 403, "{path}");
    }
    let old = format!("http://127.0.0.1:{port}/pc/api/network/open-settings");
    let gone = c.post(&old).header("X-PS", "1").send().await.unwrap();
    assert_eq!(gone.status(), 404);
}

fn fresh_core(tag: &str) -> Arc<Core> {
    let dir = std::env::temp_dir().join(format!(
        "sharebhai-{tag}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    core_at(&dir.join("history.db"))
}

fn core_at(db: &std::path::Path) -> Arc<Core> {
    let cfg = Config {
        clipboard: false,
        ..Config::default()
    };
    Arc::new(
        Core::new(cfg, 0, Some(std::net::Ipv4Addr::LOCALHOST)).with_store(Store::open(db).unwrap()),
    )
}

#[tokio::test]
async fn a_public_network_is_refused_unless_the_person_agreed() {
    use phone_share::firewall::Network;
    use phone_share::server::{LanError, open_lan_on};
    let core = fresh_core("public");
    let err = open_lan_on(core.clone(), false, Network::Public, Some("net-a"))
        .await
        .unwrap_err();
    assert!(matches!(err, LanError::Public));
    assert!(
        err.to_string()
            .starts_with("This network is set to Public.")
    );
    assert!(err.to_string().contains("Private"));
    assert!(!core.lan_open());
    assert_eq!(core.snapshot()["lan"]["error"], err.to_string());
    assert_eq!(core.snapshot()["lan"]["publicBlocked"], true);

    open_lan_on(core.clone(), false, Network::Private, None)
        .await
        .unwrap();
    assert_eq!(core.snapshot()["lan"]["publicBlocked"], false);
}

#[tokio::test]
async fn other_lan_failures_are_not_reported_as_a_public_block() {
    let core = fresh_core("other-fail");
    core.set_lan(false, false, Some("Could not listen".into()));
    assert_eq!(core.snapshot()["lan"]["publicBlocked"], false);
    assert_eq!(
        fresh_core("never").snapshot()["lan"]["publicBlocked"],
        false
    );
}

#[tokio::test]
async fn a_public_network_opens_when_the_request_says_allow_public() {
    use phone_share::firewall::Network;
    use phone_share::server::open_lan_on;
    let core = fresh_core("public-ok");
    open_lan_on(core.clone(), true, Network::Public, Some("net-a"))
        .await
        .unwrap();
    assert!(core.lan_open());
}

#[tokio::test]
async fn private_domain_and_unknown_networks_open_without_asking() {
    use phone_share::firewall::Network;
    use phone_share::server::open_lan_on;
    for (i, n) in [Network::Private, Network::Domain, Network::Unknown]
        .into_iter()
        .enumerate()
    {
        let core = fresh_core(&format!("private{i}"));
        open_lan_on(core.clone(), false, n, None).await.unwrap();
        assert!(core.lan_open());
    }
}

fn temp_db(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sharebhai-{tag}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("history.db")
}

#[tokio::test]
async fn agreeing_once_is_remembered_for_that_network_across_restarts() {
    use phone_share::firewall::Network;
    use phone_share::server::{LanError, open_lan_on};
    let db = temp_db("remember");
    let first = core_at(&db);
    open_lan_on(first.clone(), true, Network::Public, Some("net-a"))
        .await
        .unwrap();
    assert_eq!(first.snapshot()["lan"]["public"], true);
    drop(first);

    let again = core_at(&db);
    open_lan_on(again.clone(), false, Network::Public, Some("net-a"))
        .await
        .unwrap();
    assert!(again.lan_open());
    assert_eq!(again.snapshot()["lan"]["public"], true);

    let elsewhere = core_at(&db);
    let err = open_lan_on(elsewhere.clone(), false, Network::Public, Some("net-b"))
        .await
        .unwrap_err();
    assert!(matches!(err, LanError::Public));
    assert_eq!(elsewhere.snapshot()["lan"]["public"], false);
}

#[tokio::test]
async fn a_public_network_with_no_readable_identity_is_never_remembered() {
    use phone_share::firewall::Network;
    use phone_share::server::open_lan_on;
    let db = temp_db("noid");
    let first = core_at(&db);
    open_lan_on(first.clone(), true, Network::Public, None)
        .await
        .unwrap();
    let again = core_at(&db);
    assert!(
        open_lan_on(again, false, Network::Public, None)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn forgetting_the_choice_closes_the_address_and_asks_again() {
    use phone_share::firewall::Network;
    use phone_share::server::open_lan_on;
    let db = temp_db("forget");
    let core = core_at(&db);
    open_lan_on(core.clone(), true, Network::Public, Some("net-a"))
        .await
        .unwrap();
    phone_share::server::forget_public(&core).await.unwrap();
    assert!(!core.lan_open());
    assert_eq!(core.snapshot()["lan"]["public"], false);
    let again = core_at(&db);
    assert!(
        open_lan_on(again, false, Network::Public, Some("net-a"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_private_network_never_reports_a_public_choice() {
    use phone_share::firewall::Network;
    use phone_share::server::open_lan_on;
    let core = fresh_core("private-flag");
    open_lan_on(core.clone(), false, Network::Private, Some("home"))
        .await
        .unwrap();
    assert_eq!(core.snapshot()["lan"]["public"], false);
}

#[test]
fn the_network_key_is_the_sorted_ids_of_the_public_networks() {
    use phone_share::firewall::network_key;
    assert_eq!(network_key(&[]), None);
    assert_eq!(network_key(&["b".into()]), Some("b".into()));
    assert_eq!(network_key(&["b".into(), "a".into()]), Some("a+b".into()));
}
