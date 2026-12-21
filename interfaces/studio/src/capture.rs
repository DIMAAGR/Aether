//! Draws pages with the real Metal renderer and no window, so a capture never
//! takes the screen, the keyboard or a permission from the person at the Mac.
//!
//! ```sh
//! STUDIO_CAPTURE=/tmp/shots cargo test capture -- --ignored
//! ```
//! `STUDIO_WORKSPACE` names the checkout, `STUDIO_SHOTS` lists
//! `file:page[:WIDTHxHEIGHT][:light|dark|user][:key=value]` separated by spaces.
use crate::{Launch, collect::Page, prefs::Appearance, studio::Studio};
use gpui::{HeadlessAppContext, px, size};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

fn shot(spec: &str, workspace: &std::path::Path) -> (String, Launch) {
    let mut parts = spec.split(':');
    let file = parts.next().unwrap_or_default().to_string();
    let mut launch = Launch {
        workspace: Some(workspace.to_path_buf()),
        page: Some(Page::Overview),
        appearance: Some(Appearance::Dark),
        size: Some((1440., 1024.)),
        ..Launch::default()
    };
    let name = parts.next().unwrap_or(&file).to_lowercase();
    launch.page = Page::all().find(|p| p.name().to_lowercase().starts_with(&name));
    for part in parts {
        match part {
            "light" => launch.appearance = Some(Appearance::Light),
            "dark" => launch.appearance = Some(Appearance::Dark),
            "user" => launch.user = true,
            _ if part.contains('=') => launch.state.push(part.into()),
            _ => {
                let (w, h) = part.split_once('x').expect("WIDTHxHEIGHT");
                launch.size = Some((w.parse().unwrap(), h.parse().unwrap()));
            }
        }
    }
    (file, launch)
}

#[test]
#[ignore = "writes images of a real checkout"]
fn capture() {
    let out = PathBuf::from(std::env::var_os("STUDIO_CAPTURE").expect("STUDIO_CAPTURE"));
    std::fs::create_dir_all(&out).unwrap();
    let workspace = std::env::var_os("STUDIO_WORKSPACE").map_or_else(
        || PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")),
        PathBuf::from,
    );
    let shots = std::env::var("STUDIO_SHOTS").unwrap_or_else(|_| {
        Page::all()
            .map(|p| p.name().split(' ').next().unwrap().to_lowercase())
            .collect::<Vec<_>>()
            .join(" ")
    });
    let mut cx = HeadlessAppContext::with_platform(
        Arc::new(gpui_platform_apple::AppleTextSystem::new()),
        Arc::new(crate::assets::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.allow_parking();
    cx.update(|cx| {
        crate::assets::fonts(cx);
        crate::input::bind(cx);
        crate::keys(cx);
    });
    for spec in shots.split_whitespace() {
        let (file, launch) = shot(spec, &workspace);
        assert!(launch.page.is_some(), "no page in {spec}");
        let (w, h) = launch.size.unwrap();
        let window = cx
            .open_window(size(px(w), px(h)), |window, cx| {
                gpui::AppContext::new(cx, |cx| Studio::new(launch, window, cx))
            })
            .unwrap();
        let begun = Instant::now();
        let mut ready = None;
        while begun.elapsed() < Duration::from_secs(20) {
            cx.run_until_parked();
            let pending = window
                .update(&mut cx, |s, _, _| s.data.pending(&s.feeds()))
                .unwrap();
            // Images and highlighted text settle a few frames after the data.
            if !pending && ready.get_or_insert_with(Instant::now).elapsed().as_millis() > 400 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
            cx.advance_clock(Duration::from_millis(50));
        }
        let took = ready.map(|r| r.duration_since(begun).as_millis());
        cx.update_window(window.into(), |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
        let image = cx.capture_screenshot(window.into()).unwrap();
        image.save(out.join(format!("{file}.png"))).unwrap();
        println!(
            "{file} · {}x{} · data {took:?} ms",
            image.width(),
            image.height()
        );
        window.update(&mut cx, |_, w, _| w.remove_window()).unwrap();
        cx.run_until_parked();
    }
}
