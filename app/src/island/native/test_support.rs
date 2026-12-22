use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use phone_share::core::{Config, Core};

static NEXT: AtomicU32 = AtomicU32::new(0);

pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sharebhai-native-{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

pub fn test_core(name: &str) -> Core {
    let dir = temp_dir(name);
    Core::new(
        Config {
            clipboard: false,
            receive_dir: Some(dir.join("received")),
            store_path: Some(dir.join("history.db")),
            ..Config::default()
        },
        8787,
        None,
    )
}
