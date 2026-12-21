//! Aether Studio. Observes and requests through `aether-admin`. It holds no
//! runtime authority, and closing it stops no session.
mod assets;
#[cfg(test)]
mod capture;
mod collect;
mod input;
mod overlay;
mod pages;
mod prefs;
mod presenter;
mod studio;
mod theme;
mod ui;
#[cfg(test)]
mod usage;

use collect::Page;
use gpui::{
    App, Bounds, KeyBinding, Menu, MenuItem, TitlebarOptions, WindowBounds, WindowOptions, actions,
    point, prelude::*, px, size,
};
use studio::Studio;

actions!(
    studio,
    [
        Palette,
        Sidebar,
        Refresh,
        Install,
        Find,
        Preferences,
        Dismiss,
        Up,
        Down,
        Accept,
        Quit,
        Back,
        Page1,
        Page2,
        Page3,
        Page4,
        Page5,
        Page6,
        Page7,
        Page8,
        Page9,
    ]
);

/// Options for tests and screenshots. A normal launch uses none of them.
#[derive(Default)]
pub struct Launch {
    pub workspace: Option<std::path::PathBuf>,
    pub page: Option<Page>,
    pub appearance: Option<prefs::Appearance>,
    pub user: bool,
    /// Opens without taking the keyboard from the application in use.
    pub background: bool,
    pub size: Option<(f32, f32)>,
    pub state: Vec<String>,
}

fn arguments() -> Result<Launch, String> {
    let mut l = Launch::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--workspace" => l.workspace = Some(value()?.into()),
            "--page" => {
                let v = value()?.to_lowercase();
                l.page = Some(
                    Page::all()
                        .find(|p| p.name().to_lowercase().starts_with(&v))
                        .ok_or("unknown page")?,
                );
            }
            "--appearance" => {
                l.appearance = Some(match value()?.as_str() {
                    "light" => prefs::Appearance::Light,
                    "dark" => prefs::Appearance::Dark,
                    _ => prefs::Appearance::Auto,
                })
            }
            "--user" => l.user = true,
            "--background" => l.background = true,
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or("--size WIDTHxHEIGHT")?;
                l.size = Some((
                    w.parse().map_err(|_| "invalid width")?,
                    h.parse().map_err(|_| "invalid height")?,
                ));
            }
            "--state" => l.state.push(value()?),
            "--version" => {
                println!("aether-studio {}", aether_admin::release::label(version()));
                std::process::exit(0);
            }
            // LaunchServices may pass a process serial number.
            a if a.starts_with("-psn") => (),
            _ => return Err(format!("unknown option {a}")),
        }
    }
    Ok(l)
}

/// Studio is delivered with the runtime it administers, so both carry the
/// version of the root manifest.
pub fn version() -> &'static str {
    include_str!("../../../Cargo.toml")
        .lines()
        .find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"'))
        .unwrap_or_default()
}

/// Path of a `file://` URL that names an APK.
fn package(url: &str) -> Option<std::path::PathBuf> {
    let raw = url.strip_prefix("file://")?.as_bytes();
    let mut path = Vec::with_capacity(raw.len());
    let mut at = 0;
    while at < raw.len() {
        let hex = (raw[at] == b'%')
            .then(|| std::str::from_utf8(raw.get(at + 1..at + 3)?).ok())
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        path.push(hex.unwrap_or(raw[at]));
        at += if hex.is_some() { 3 } else { 1 };
    }
    let path = std::path::PathBuf::from(String::from_utf8(path).ok()?);
    (path.is_absolute() && path.extension()?.eq_ignore_ascii_case("apk")).then_some(path)
}

pub fn keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-k", Palette, None),
        KeyBinding::new("cmd-\\", Sidebar, None),
        KeyBinding::new("cmd-r", Refresh, None),
        KeyBinding::new("cmd-o", Install, None),
        KeyBinding::new("cmd-f", Find, None),
        KeyBinding::new("cmd-,", Preferences, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-w", Quit, None),
        KeyBinding::new("cmd-[", Back, None),
        KeyBinding::new("escape", Dismiss, None),
        KeyBinding::new("up", Up, None),
        KeyBinding::new("down", Down, None),
        KeyBinding::new("enter", Accept, None),
        KeyBinding::new("cmd-1", Page1, None),
        KeyBinding::new("cmd-2", Page2, None),
        KeyBinding::new("cmd-3", Page3, None),
        KeyBinding::new("cmd-4", Page4, None),
        KeyBinding::new("cmd-5", Page5, None),
        KeyBinding::new("cmd-6", Page6, None),
        KeyBinding::new("cmd-7", Page7, None),
        KeyBinding::new("cmd-8", Page8, None),
        KeyBinding::new("cmd-9", Page9, None),
    ]);
}

fn menus(cx: &mut App) {
    cx.set_menus([
        Menu::new("Aether Studio").items([
            MenuItem::action("Settings…", Preferences),
            MenuItem::separator(),
            MenuItem::action("Quit Aether Studio", Quit),
        ]),
        Menu::new("File").items([MenuItem::action("Install APK…", Install)]),
        Menu::new("Edit").items([
            MenuItem::action("Cut", input::Cut),
            MenuItem::action("Copy", input::Copy),
            MenuItem::action("Paste", input::Paste),
            MenuItem::action("Select All", input::SelectAll),
            MenuItem::separator(),
            MenuItem::action("Find", Find),
        ]),
        Menu::new("View").items([
            MenuItem::action("Command Palette", Palette),
            MenuItem::action("Toggle Sidebar", Sidebar),
            MenuItem::action("Refresh", Refresh),
        ]),
    ]);
}

fn main() {
    let launch = match arguments() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("aether-studio: {e}");
            std::process::exit(2);
        }
    };
    assets::antialias();
    let app = gpui_platform::application().with_assets(assets::Assets);
    // Files arrive from the Finder before or after the window exists.
    let (urls, opened) = async_channel::unbounded::<Vec<String>>();
    app.on_open_urls(move |list| {
        let _ = urls.try_send(list);
    });
    app.run(move |cx: &mut App| {
        assets::fonts(cx);
        input::bind(cx);
        keys(cx);
        menus(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let front = !launch.background;
        let (w, h) = launch.size.unwrap_or((1440., 1024.));
        let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                focus: front,
                window_min_size: Some(size(px(820.), px(560.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Aether Studio".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(15.), px(17.))),
                }),
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| Studio::new(launch, window, cx)),
        );
        cx.spawn(async move |cx| {
            let studio = match opening.await {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("aether-studio: the window could not open: {e:#}");
                    return cx.update(|cx| cx.quit());
                }
            };
            while let Ok(list) = opened.recv().await {
                if let Some(apk) = list.iter().find_map(|u| package(u)) {
                    let _ = studio.update(cx, |s, _, cx| s.inspect(apk, cx));
                }
            }
        })
        .detach();
        if front {
            cx.activate(true);
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_version_is_the_runtime_version() {
        assert!(aether_admin::release::label(super::version()).contains("build "));
    }
    #[test]
    fn only_local_packages_open() {
        let p = |u: &str| super::package(u).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(
            p("file:///a/My%20App.apk").as_deref(),
            Some("/a/My App.apk")
        );
        assert_eq!(p("file:///a/%zz.APK").as_deref(), Some("/a/%zz.APK"));
        for u in [
            "https://a/b.apk",
            "file:///a/b.txt",
            "file://b.apk",
            "/a/b.apk",
            "file:///a%2",
        ] {
            assert_eq!(p(u), None, "{u}");
        }
    }
}
