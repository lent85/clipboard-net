use std::{path::Path, process::Command};

fn resolve_app_version() -> String {
    for key in ["CLIPNET_BUILD_VERSION", "CLIPNET_VERSION_OVERRIDE"] {
        if let Ok(value) = std::env::var(key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return trimmed.to_owned();
            }
        }
    }

    if let Some(manifest_dir) = std::env::var_os("CARGO_MANIFEST_DIR") {
        let root = Path::new(&manifest_dir).join("../..");
        let script = root.join("scripts/resolve-build-version.mjs");
        if script.is_file() {
            if let Ok(output) = Command::new("node")
                .arg(&script)
                .current_dir(&root)
                .output()
            {
                if output.status.success() {
                    let resolved = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                    if !resolved.is_empty() {
                        return resolved;
                    }
                }
            }
        }
    }

    std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_owned())
}

fn main() {
    println!("cargo:rerun-if-env-changed=CLIPNET_BUILD_VERSION");
    println!("cargo:rerun-if-env-changed=CLIPNET_VERSION_OVERRIDE");
    println!("cargo:rerun-if-changed=../../target/build-version/revisions.json");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    println!(
        "cargo:rustc-env=CLIPNET_APP_VERSION={}",
        resolve_app_version()
    );

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=clipboard-net.rc");
        println!("cargo:rerun-if-changed=icons/icon.ico");
        embed_resource::compile("clipboard-net.rc", embed_resource::NONE)
            .manifest_required()
            .expect("failed to embed ClipboardNet GPUI icon");
    }
}
