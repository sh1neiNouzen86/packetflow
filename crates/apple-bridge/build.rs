//! Regenerate the public C header with cbindgen and verify the checked-in
//! copy under `include/` matches byte for byte. The build fails if the
//! checked-in header is stale, so Swift always compiles against the header
//! the Rust code actually implements. Regeneration instructions live in
//! `crates/apple-bridge/README.md`.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let crate_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by Cargo");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set by Cargo"));
    let checked_in = PathBuf::from(&crate_dir)
        .join("include")
        .join("packetflow_apple_bridge.h");

    let config = cbindgen::Config::from_file(PathBuf::from(&crate_dir).join("cbindgen.toml"))
        .expect("cbindgen.toml must parse");
    let bindings = cbindgen::Builder::new()
        .with_crate(&crate_dir)
        .with_config(config)
        .generate()
        .expect("cbindgen must generate bindings for apple-bridge");

    let generated_path = out_dir.join("packetflow_apple_bridge.h");
    bindings.write_to_file(&generated_path);

    let generated = fs::read(&generated_path).expect("generated header must be readable");
    let checked = fs::read(&checked_in).unwrap_or_else(|_| {
        panic!(
            "checked-in C header is missing: copy {} to {}",
            generated_path.display(),
            checked_in.display()
        )
    });
    if generated != checked {
        panic!(
            "checked-in C header is stale: copy {} to {}",
            generated_path.display(),
            checked_in.display()
        );
    }

    println!("cargo:rerun-if-changed=src/lib.rs");
    println!("cargo:rerun-if-changed=cbindgen.toml");
    println!("cargo:rerun-if-changed=include/packetflow_apple_bridge.h");
    println!("cargo:rerun-if-changed=build.rs");
}
