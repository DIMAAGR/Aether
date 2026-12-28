//! Invokes the permanent `tools/profile/` collector and HTML report builder.

use super::options::ProfileOptions;
use super::{CoreRequest, ProfileRequest};
use crate::interfaces::cli::exit;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(any(test, not(feature = "telemetry")))]
pub(crate) fn run_profile(request: &ProfileRequest) -> i32 {
    run_profile_with(request, |_| {
        eprintln!("profile: Core capture is unavailable in this command");
        exit::HOST
    })
}

/// Seleção exclusiva. Uma recusa ou falha do Core deve chegar à interface
/// sem acionar nova abertura ou disparar o laboratório como recuperação.
pub(crate) fn run_profile_with(
    request: &ProfileRequest,
    core: impl FnOnce(&CoreRequest) -> i32,
) -> i32 {
    match request {
        ProfileRequest::Lab(opts) => run_lab(opts),
        ProfileRequest::Core(opts) => core(opts),
    }
}

fn run_lab(opts: &ProfileOptions) -> i32 {
    let app_key = match opts.collector_app_key() {
        Ok(k) => k,
        Err(msg) => {
            eprintln!("profile: {msg}");
            return exit::USAGE;
        }
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let collect = root.join("tools/profile/collect.py");
    let build_report = root.join("tools/profile/build_report.py");
    let prof_bin = root.join("target/profile-build/release/aether");
    if !collect.is_file() || !build_report.is_file() {
        eprintln!(
            "profile: tools/profile scripts not found in {}",
            root.display()
        );
        return exit::HOST;
    }
    if !prof_bin.is_file() {
        eprintln!(
            "profile: instrumented binary missing at {}. Build with:\n  CARGO_BUILD_JOBS=2 cargo build --release --features keystore,alloc-profile --target-dir target/profile-build --config 'profile.release.debug=\"line-tables-only\"'",
            prof_bin.display()
        );
        return exit::HOST;
    }
    let out_dir = format!("target/profile/cli-{app_key}");
    let mode = if opts.deep { "deep" } else { "standard" };
    println!(
        "profile · target={app_key} focus={} mode={mode} (EXACT/SAMPLED/ESTIMATED/STATIC labeled in report)",
        opts.focuses.join(",")
    );
    let status = Command::new("python3")
        .current_dir(&root)
        .arg("-u")
        .arg(&collect)
        .arg("--apps")
        .arg(app_key)
        .arg("--out")
        .arg(&out_dir)
        .status();
    match status {
        Ok(s) if s.success() => {}
        Ok(s) => {
            eprintln!("profile: collector exited with {s}");
            return exit::CHILD_FAILED;
        }
        Err(e) => {
            eprintln!("profile: failed to launch python3: {e}");
            return exit::HOST;
        }
    }
    let bundle = root.join(&out_dir).join("bundle.json");
    if opts.export_json {
        if let Some(dest) = &opts.out_path {
            if let Err(e) = std::fs::copy(&bundle, dest) {
                eprintln!("profile: failed to write {dest}: {e}");
                return exit::HOST;
            }
            println!("profile · json exported to {dest}");
        } else {
            println!("profile · json bundle at {}", bundle.display());
        }
        return exit::OK;
    }
    let default_html = root.join(&out_dir).join("map.html");
    let html_out = opts
        .out_path
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or(default_html);
    let html_status = Command::new("python3")
        .current_dir(&root)
        .arg(&build_report)
        .arg(&bundle)
        .arg("--out")
        .arg(&html_out)
        .status();
    match html_status {
        Ok(s) if s.success() => {
            print_summary(&bundle, &html_out, opts.export_html);
            exit::OK
        }
        Ok(s) => {
            eprintln!("profile: report builder exited with {s}");
            exit::CHILD_FAILED
        }
        Err(e) => {
            eprintln!("profile: failed to launch report builder: {e}");
            exit::HOST
        }
    }
}

fn print_summary(bundle: &Path, html_out: &Path, explicit_html: bool) {
    println!("profile · bundle: {}", bundle.display());
    if explicit_html || html_out.is_file() {
        println!("profile · interactive offline HTML: {}", html_out.display());
    }
}
