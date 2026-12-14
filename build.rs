use std::{env, process::Command};

/// ggml's Metal backend checks the macOS version at run time through a clang
/// builtin. It lives in clang's runtime library, which rustc does not link, and is
/// only called when the deployment target is older than the APIs being checked.
fn link_clang_runtime() {
    let output = Command::new("xcrun")
        .args(["clang", "--print-resource-dir"])
        .output()
        .expect("run xcrun clang");
    assert!(
        output.status.success(),
        "xcrun clang --print-resource-dir failed"
    );
    let dir = String::from_utf8(output.stdout).expect("the clang path is UTF-8");
    println!(
        "cargo::rustc-link-arg={}/lib/darwin/libclang_rt.osx.a",
        dir.trim()
    );
}

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        link_clang_runtime();
    }
}
