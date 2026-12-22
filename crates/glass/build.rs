#[path = "src/shapes_parse.rs"]
mod shapes_parse;
#[path = "src/tokens_parse.rs"]
mod tokens_parse;

use std::{env, fs, path::PathBuf};

fn read(path: &PathBuf) -> String {
    println!("cargo:rerun-if-changed={}", path.display());
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ui = manifest.join("../../web/src/ui");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());

    let tokens = tokens_parse::emit(&read(&ui.join("tokens.css")))
        .unwrap_or_else(|e| panic!("web/src/ui/tokens.css: {e}"));
    fs::write(out.join("tokens.rs"), tokens).unwrap();

    let faces = shapes_parse::emit_faces(&read(&ui.join("Bhai/shapes.ts")))
        .unwrap_or_else(|e| panic!("web/src/ui/Bhai/shapes.ts: {e}"));
    let icons = shapes_parse::emit_icons(&read(&ui.join("Icon/shapes.ts")))
        .unwrap_or_else(|e| panic!("web/src/ui/Icon/shapes.ts: {e}"));
    fs::write(out.join("shapes.rs"), format!("{faces}\n{icons}")).unwrap();
}
