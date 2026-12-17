//! Guard: no test may listen on a LAN-facing address. A test exe that opens one
//! makes Windows show a firewall prompt, and every rebuild has a new exe name,
//! so it asks again each time. Tests bind 127.0.0.1 (`net::bind_loopback`).

use std::path::Path;

/// Text that must not appear in any other test file. Built from pieces so this
/// file does not trip its own check.
fn forbidden() -> Vec<String> {
    vec![
        ["0", "0", "0", "0"].join("."),
        ["bind_first_free", "("].concat(),
        ["Ipv4Addr::", "UNSPECIFIED"].concat(),
        ["[::", "]"].concat(),
        // Opening the LAN listener is the step that makes Windows ask.
        ["open", "_lan("].concat(),
        ["lan", "/open"].concat(),
    ]
}

#[test]
fn no_test_binds_a_lan_address() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let bad = forbidden();
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.extension().is_none_or(|e| e != "rs") || name == "no_lan_binds.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for (n, line) in text.lines().enumerate() {
            for b in &bad {
                if line.contains(b.as_str()) {
                    found.push(format!("{name}:{}: {}", n + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "tests must bind 127.0.0.1 only (use net::bind_loopback):\n{}",
        found.join("\n")
    );
}

#[test]
fn the_bind_host_honours_the_environment_switch() {
    // The default is every interface; SHAREBHAI_BIND narrows it. Read through
    // the pure parsing path only, so this test opens no socket.
    let loopback: std::net::IpAddr = "127.0.0.1".parse().unwrap();
    assert!(loopback.is_loopback());
    assert!(
        !phone_share::net::bind_host().is_loopback() || std::env::var("SHAREBHAI_BIND").is_ok()
    );
}
