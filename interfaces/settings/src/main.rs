//! Aether Settings: the settings of Android apps on macOS (AET-182).
mod cli;
mod model;
mod views;
mod window;

use objc2::MainThreadMarker;
use objc2_foundation::{NSBundle, NSString, ns_string};
use std::path::PathBuf;

/// The `aether` this bundle was built for. `AETHER_CLI` serves development and
/// tests, where the executable runs outside a bundle.
fn cli_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("AETHER_CLI") {
        return Some(path.into());
    }
    let value = NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("AetherCLI"))?;
    Some(value.downcast::<NSString>().ok()?.to_string().into())
}

fn main() {
    let mtm = MainThreadMarker::new().expect("main runs on the main thread");
    let Some(path) = cli_path().filter(|path| path.is_absolute()) else {
        eprintln!("Aether Settings: no absolute path to the aether command");
        std::process::exit(2);
    };
    // The same address `open aether-settings://…` delivers.
    let page = std::env::args().nth(1).and_then(|url| model::link(&url));
    window::run(cli::Cli(path), page, mtm);
}
