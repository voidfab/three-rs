//! The backend every native device is opened on comes from one place,
//! `three_rs::BACKENDS`: Vulkan on Linux and Windows, Metal on every Apple
//! target (macOS and iOS, where there is no Vulkan driver to pick), the
//! browser's WebGPU on wasm32.
//!
//! After upstream oneilltomhq/three-rs#366 (erkamyaman, "renderer: Metal on
//! Apple targets"): the `heli` demo still named Vulkan and so panicked on a
//! Mac before its first frame, and the Metal choice keyed on `macos` alone, so
//! an iOS build picked Vulkan.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if name == "target" || name == "node_modules" || name == "dist" {
            continue;
        }
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// No device in the tree names a backend of its own: each takes
/// `three_rs::BACKENDS`, which `src/renderer/mod.rs` alone defines.
#[test]
fn every_instance_in_the_tree_takes_backends() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in [
        "src", "addons", "examples", "tests", "pages", "web/src", "sdf-text",
    ] {
        rust_files(&root.join(dir), &mut files);
    }
    assert!(files.len() > 100, "the walk found {} files", files.len());
    let needles = [
        concat!("Backends", "::VULKAN"),
        concat!("Backends", "::METAL"),
        concat!("Backends", "::GL"),
    ];
    // the definition, and this file, which names METAL to check it
    let skip = [root.join("src/renderer/mod.rs"), root.join(file!())];
    let mut named = Vec::new();
    for file in files.iter().filter(|f| !skip.contains(f)) {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        for (line, content) in text.lines().enumerate() {
            if needles.iter().any(|n| content.contains(n)) {
                named.push(format!(
                    "{}:{}: {}",
                    file.strip_prefix(root).unwrap_or(file).display(),
                    line + 1,
                    content.trim()
                ));
            }
        }
    }
    assert!(
        named.is_empty(),
        "these name a backend instead of three_rs::BACKENDS:\n{}",
        named.join("\n")
    );
}

/// Every Apple target draws on Metal, and its manifest turns wgpu's Metal
/// backend on for every Apple target, not macOS alone.
#[test]
fn apple_targets_draw_on_metal() {
    #[cfg(target_vendor = "apple")]
    assert_eq!(three_rs::BACKENDS, wgpu::Backends::METAL);

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains("[target.'cfg(target_vendor = \"apple\")'.dependencies]"),
        "Cargo.toml: wgpu's metal feature is not keyed on target_vendor = \"apple\""
    );
    let renderer = std::fs::read_to_string(root.join("src/renderer/mod.rs")).unwrap();
    assert!(
        renderer.contains("#[cfg(target_vendor = \"apple\")]\npub const BACKENDS"),
        "src/renderer/mod.rs: BACKENDS is not METAL on every Apple target"
    );
}
