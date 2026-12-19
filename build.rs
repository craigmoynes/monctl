use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=src/menu.m");
    if env::var("TARGET").unwrap() != "aarch64-apple-darwin" {
        return;
    }
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("menu.o");
    let status = Command::new("clang")
        .args([
            "-arch",
            "arm64",
            "-fobjc-arc",
            "-Wall",
            "-c",
            "src/menu.m",
            "-o",
        ])
        .arg(&object)
        .status()
        .expect("Install Xcode Command Line Tools to build the menu");
    assert!(status.success(), "Menu compilation failed");
    println!("cargo:rustc-link-arg={}", object.display());
    println!("cargo:rustc-link-lib=framework=Cocoa");
    println!("cargo:rustc-link-lib=framework=Carbon");
}
