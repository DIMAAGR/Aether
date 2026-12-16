// CryptoKit is linked only by the opt-in custodian profile.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var_os("CARGO_FEATURE_KEYSTORE").is_none() {
        return;
    }
    let source = "src/platforms/macos/key_wrapping.swift";
    let user = "src/platforms/macos/user_keys.swift";
    println!("cargo:rerun-if-changed={user}");
    println!("cargo:rerun-if-changed={source}");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mac = "src/platforms/macos";
    let header = format!("{mac}/frame_reader.h");
    let presenter = format!("{mac}/android_window.swift");
    println!("cargo:rerun-if-changed={header}");
    println!("cargo:rerun-if-changed={presenter}");
    let window = Command::new("xcrun")
        .args([
            "--sdk",
            "macosx",
            "swiftc",
            "-warnings-as-errors",
            "-parse-as-library",
            "-import-objc-header",
            &header,
            &presenter,
            "-o",
        ])
        .arg(out.join("aether-window"))
        .status()
        .unwrap();
    assert!(window.success(), "AppKit build failed");
    let found = Command::new("xcrun")
        .args(["--find", "swiftc"])
        .output()
        .unwrap();
    assert!(found.status.success(), "swiftc not found");
    let compiler = PathBuf::from(String::from_utf8(found.stdout).unwrap().trim());
    let libraries = compiler
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("lib/swift/macosx");
    let status = Command::new("xcrun")
        .args(["--sdk", "macosx", "swiftc"])
        .args([
            "-O",
            "-parse-as-library",
            "-warnings-as-errors",
            "-emit-library",
            "-static",
            "-module-name",
            "AetherKeyWrapping",
            source,
            user,
            "-o",
        ])
        .arg(out.join("libaether_keys.a"))
        .status()
        .unwrap();
    assert!(status.success(), "CryptoKit compilation failed");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={}", libraries.display());
    println!("cargo:rustc-link-search=native=/usr/lib/swift");
    println!("cargo:rustc-link-lib=static=aether_keys");
}
