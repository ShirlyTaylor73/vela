fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        link_clang_runtime();
    }
    tauri_build::build()
}

/// ONNX Runtime uses `@available` checks, which need a function from clang's
/// runtime library. Rust links with `-nodefaultlibs`, and its own copy of that
/// function does not survive LTO.
fn link_clang_runtime() {
    let output = std::process::Command::new("clang")
        .arg("--print-resource-dir")
        .output()
        .expect("clang (Xcode Command Line Tools) is required to build on macOS");
    let dir = String::from_utf8_lossy(&output.stdout);
    println!(
        "cargo:rustc-link-arg={}/lib/darwin/libclang_rt.osx.a",
        dir.trim()
    );
}
