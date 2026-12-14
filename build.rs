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

/// The engine links `vulkan-1.lib` by name only; the SDK keeps it in its own directory.
fn find_vulkan_sdk() {
    println!("cargo::rerun-if-env-changed=VULKAN_SDK");
    if let Ok(sdk) = env::var("VULKAN_SDK") {
        println!("cargo::rustc-link-search=native={sdk}/Lib");
    }
}

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    match env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => link_clang_runtime(),
        Ok("windows") if env::var_os("CARGO_FEATURE_VULKAN").is_some() => find_vulkan_sdk(),
        _ => {}
    }
}
