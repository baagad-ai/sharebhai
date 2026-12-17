fn main() {
    println!("cargo:rerun-if-changed=web/dist");
    for page in ["web/dist/phone.html", "web/dist/island.html"] {
        if !std::path::Path::new(page).exists() {
            panic!("{page} is missing. Run npm --prefix web run build first.");
        }
    }
}
