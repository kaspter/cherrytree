//! Build-time manifest for the embedded tree sidebar SVG icons.
//!
//! Walks `assets/icons/*.svg`, sorts the stock icon names, and emits an
//! `include_bytes!`-backed static slice into `OUT_DIR`. The tree icon registry
//! (`src/tree/icons.rs`) includes the generated manifest; no icon is read from
//! `out/` or a system icon theme at runtime.

use std::fs;
use std::path::PathBuf;

fn main() {
    let icons_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
    let mut names: Vec<String> = fs::read_dir(&icons_dir)
        .expect("assets/icons directory exists")
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".svg").map(str::to_string)
        })
        .collect();
    names.sort();

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR is set by Cargo");
    let out = PathBuf::from(out_dir).join("icons_manifest.rs");
    let mut manifest = String::new();
    manifest.push_str(&format!(
        "pub static ICONS: [(&str, &[u8]); {}] = [\n",
        names.len()
    ));
    for name in &names {
        let absolute = icons_dir.join(format!("{name}.svg"));
        manifest.push_str(&format!(
            "  ({:?}, include_bytes!({:?})),\n",
            name, absolute
        ));
    }
    manifest.push_str("];\n");

    fs::write(&out, manifest).expect("write generated icons manifest");
    println!("cargo:rerun-if-changed={}", icons_dir.display());
}
