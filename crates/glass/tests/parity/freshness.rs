use std::fs;
use std::path::Path;

use serde_json::Value;

const FIX: &str = "npm --prefix web run native:oracle";

fn fnv1a(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash = (*hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn is_test_file(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    stem.ends_with(".test") && !ext.is_empty() && ext.bytes().all(|b| b.is_ascii_lowercase())
}

fn walk(web_root: &Path, rel: &str, out: &mut Vec<String>) -> std::io::Result<()> {
    let mut names: Vec<String> = fs::read_dir(web_root.join(rel))?
        .map(|entry| entry.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<Result<_, _>>()?;
    names.sort();
    for name in names {
        let child = format!("{rel}/{name}");
        if web_root.join(&child).is_dir() {
            walk(web_root, &child, out)?;
        } else if !is_test_file(&name) {
            out.push(child);
        }
    }
    Ok(())
}

fn strings(manifest: &Value, key: &str) -> Vec<String> {
    manifest[key]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

pub fn input_files(web_root: &Path, manifest: &Value) -> std::io::Result<Vec<String>> {
    let mut out = Vec::new();
    for root in strings(manifest, "roots") {
        walk(web_root, &root, &mut out)?;
    }
    out.extend(strings(manifest, "files"));
    out.sort();
    Ok(out)
}

pub fn hash_inputs(web_root: &Path, manifest: &Value) -> std::io::Result<String> {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for rel in input_files(web_root, manifest)? {
        fnv1a(&mut hash, rel.as_bytes());
        fnv1a(&mut hash, &[0]);
        let raw = fs::read(web_root.join(&rel))?;
        let text: Vec<u8> = raw.into_iter().filter(|b| *b != 13).collect();
        fnv1a(&mut hash, &text);
        fnv1a(&mut hash, &[0]);
    }
    Ok(format!("{hash:016x}"))
}

pub fn check(oracle: &Path, web_root: &Path) -> Result<(), String> {
    let path = oracle.join("manifest.json");
    let missing = || {
        format!(
            "native oracle is stale (no manifest at {}, so its inputs are unknown): run {FIX}",
            path.display()
        )
    };
    let text = fs::read_to_string(&path).map_err(|_| missing())?;
    let manifest: Value = serde_json::from_str(&text).map_err(|_| missing())?;
    let want = manifest["hash"].as_str().ok_or_else(missing)?;
    let when = manifest["writtenAt"].as_str().unwrap_or("an unknown time");
    let got = hash_inputs(web_root, &manifest).map_err(|e| {
        format!("native oracle is stale (an input it was built from is gone: {e}, written {when}): run {FIX}")
    })?;
    if got == want {
        Ok(())
    } else {
        Err(format!(
            "native oracle is stale (inputs changed since {when}; manifest {want}, now {got}): run {FIX}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("sharebhai-fresh-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("web/src/island")).unwrap();
            fs::create_dir_all(dir.join("web/scripts")).unwrap();
            fs::create_dir_all(dir.join("oracle")).unwrap();
            fs::write(dir.join("web/src/island/a.css"), "a { color: red }\r\n").unwrap();
            fs::write(dir.join("web/src/island/a.test.ts"), "ignored").unwrap();
            fs::write(dir.join("web/scripts/native-oracle.mjs"), "run()").unwrap();
            Scratch(dir)
        }

        fn web(&self) -> PathBuf {
            self.0.join("web")
        }

        fn oracle(&self) -> PathBuf {
            self.0.join("oracle")
        }

        fn write_manifest(&self) {
            let mut manifest = json!({
                "roots": ["src/island"],
                "files": ["scripts/native-oracle.mjs"],
                "writtenAt": "2026-12-17T09:00:00Z",
            });
            let hash = hash_inputs(&self.web(), &manifest).unwrap();
            manifest["hash"] = json!(hash);
            fs::write(self.oracle().join("manifest.json"), manifest.to_string()).unwrap();
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_hash_matches_the_node_script_on_a_known_vector() {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        fnv1a(&mut hash, b"abc");
        assert_eq!(format!("{hash:016x}"), "e71fa2190541574b");
    }

    #[test]
    fn a_fresh_oracle_passes() {
        let s = Scratch::new("fresh");
        s.write_manifest();
        assert_eq!(check(&s.oracle(), &s.web()), Ok(()));
    }

    #[test]
    fn line_endings_do_not_change_the_hash() {
        let s = Scratch::new("crlf");
        s.write_manifest();
        fs::write(s.web().join("src/island/a.css"), "a { color: red }\n").unwrap();
        assert_eq!(check(&s.oracle(), &s.web()), Ok(()));
    }

    #[test]
    fn a_missing_manifest_names_the_fix() {
        let s = Scratch::new("missing");
        let err = check(&s.oracle(), &s.web()).unwrap_err();
        assert!(err.contains("native oracle is stale"), "{err}");
        assert!(err.contains(FIX), "{err}");
    }

    #[test]
    fn an_edited_input_is_stale_and_names_the_time_and_fix() {
        let s = Scratch::new("edited");
        s.write_manifest();
        fs::write(s.web().join("src/island/a.css"), "a { color: blue }").unwrap();
        let err = check(&s.oracle(), &s.web()).unwrap_err();
        assert!(
            err.contains("native oracle is stale (inputs changed since 2026-12-17T09:00:00Z"),
            "{err}"
        );
        assert!(err.ends_with(&format!("run {FIX}")), "{err}");
    }

    #[test]
    fn an_added_input_is_stale() {
        let s = Scratch::new("added");
        s.write_manifest();
        fs::write(s.web().join("src/island/b.css"), "b {}").unwrap();
        assert!(check(&s.oracle(), &s.web()).is_err());
    }

    #[test]
    fn a_changed_test_file_is_not_an_input() {
        let s = Scratch::new("testfile");
        s.write_manifest();
        fs::write(s.web().join("src/island/a.test.ts"), "changed").unwrap();
        assert_eq!(check(&s.oracle(), &s.web()), Ok(()));
    }

    #[test]
    fn a_removed_input_is_stale() {
        let s = Scratch::new("removed");
        s.write_manifest();
        fs::remove_file(s.web().join("scripts/native-oracle.mjs")).unwrap();
        assert!(check(&s.oracle(), &s.web()).unwrap_err().contains("stale"));
    }
}
