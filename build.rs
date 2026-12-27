// CryptoKit is linked only by the opt-in custodian profile.
use std::{env, path::PathBuf, process::Command};

/// The oldest macOS the installer accepts (tools/release/distribution.xml).
/// Without it, swiftc asks for the version of the Mac that builds.
const TARGET: &str = "arm64-apple-macos14.0";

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
    let dock = format!("{mac}/dock_loading.swift");
    println!("cargo:rerun-if-changed={dock}");
    let crash = format!("{mac}/crash_report.swift");
    println!("cargo:rerun-if-changed={crash}");
    let launcher = format!("{mac}/app_launcher.swift");
    println!("cargo:rerun-if-changed={launcher}");
    let notices = format!("{mac}/launcher_notices.swift");
    println!("cargo:rerun-if-changed={notices}");
    let status = Command::new("xcrun")
        .args([
            "--sdk",
            "macosx",
            "swiftc",
            "-target",
            TARGET,
            "-Osize",
            "-warnings-as-errors",
            "-parse-as-library",
        ])
        .arg(launcher)
        .arg(crash)
        .arg(notices)
        .arg(&dock)
        .arg("-o")
        .arg(out.join("aether-launcher"))
        .status()
        .unwrap();
    assert!(status.success(), "AppKit launcher build failed");
    let header = format!("{mac}/frame_reader.h");
    let presenter = format!("{mac}/android_window.swift");
    println!("cargo:rerun-if-changed={header}");
    println!("cargo:rerun-if-changed={presenter}");
    let compile = |output: &str, extra: &[&str]| {
        let mut swift = Command::new("xcrun");
        swift.args([
            "--sdk",
            "macosx",
            "swiftc",
            "-target",
            TARGET,
            "-warnings-as-errors",
            "-parse-as-library",
            "-import-objc-header",
            &header,
            &presenter,
            &dock,
        ]);
        let window = swift
            .args(extra)
            .arg("-o")
            .arg(out.join(output))
            .status()
            .unwrap();
        assert!(window.success(), "AppKit build failed");
    };
    compile("aether-window", &["-D", "AETHER_HOSTED_PRESENTATION"]);
    // The window opens it with the first web page of an app. Apart from it,
    // an app without pages never loads WebKit.
    let pages = format!("{mac}/web_pages.swift");
    println!("cargo:rerun-if-changed={pages}");
    let library = Command::new("xcrun")
        .args(["--sdk", "macosx", "swiftc", "-target", TARGET, "-Osize"])
        .args(["-warnings-as-errors", "-parse-as-library", "-emit-library"])
        .args(["-module-name", "AetherWeb", &pages, "-o"])
        .arg(out.join("aether-web.dylib"))
        .status()
        .unwrap();
    assert!(library.success(), "WebKit pages build failed");
    if env::var_os("CARGO_FEATURE_COUNTER_AUDIT").is_some() {
        let fixture = "tests/fixtures/graphics-buffer/counter_clicks.swift";
        println!("cargo:rerun-if-changed={fixture}");
        compile("counter-clicks", &["-D", "AETHER_COUNTER_CLICKS", fixture]);
        // The generic scripted battery reuses the same scripted-event hooks.
        let script = "tests/fixtures/graphics-buffer/app_script.swift";
        println!("cargo:rerun-if-changed={script}");
        compile(
            "app-script",
            &[
                "-D",
                "AETHER_COUNTER_CLICKS",
                "-D",
                "AETHER_APP_SCRIPT",
                script,
            ],
        );
    }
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
        .args(["--sdk", "macosx", "swiftc", "-target", TARGET])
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
