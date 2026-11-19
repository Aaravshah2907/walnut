use std::path::PathBuf;
use std::process::Command;

fn main() {
    let crate_dir = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"),
    );
    let root = crate_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("server crate is under crates/");
    let web_dir = root.join("extras/walnut-web");

    println!(
        "cargo:rerun-if-changed={}",
        web_dir.join("index.html").display()
    );
    println!("cargo:rerun-if-changed={}", web_dir.join("src").display());
    println!(
        "cargo:rerun-if-changed={}",
        web_dir.join("style.css").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        web_dir.join("Cargo.toml").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        web_dir.join("Trunk.toml").display()
    );

    let mut trunk = Command::new("trunk");
    trunk.arg("build").current_dir(&web_dir);
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        trunk.arg("--release");
    }
    let status = trunk.status().unwrap_or_else(|error| {
        panic!("`cargo build` also builds the browser app; install Trunk with `cargo install trunk --locked` (failed to start Trunk: {error})")
    });
    assert!(status.success(), "Trunk failed to build extras/walnut-web");
}
