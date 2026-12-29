//! What the Core may ask of the window besides frames: sheets, notices, files
//! and pages. Each request is one byte and a text, and it is taken or refused
//! at once. The rules are those of `android_window.swift`. What macOS has to
//! answer, such as which program opens a file, stays with the caller, who can
//! still refuse.
use std::path::{Path, PathBuf};

/// A click counts for this long, once.
const CLICK: f64 = 1.0;
const CLICK_FOR_SETTINGS: f64 = 10.0;
/// How long an app waits to ask for its settings again after a no.
const DECLINED: f64 = 60.0;
const LONGEST: usize = 4095;
const LONGEST_PATH: usize = 1024;

/// What the window sees when a request comes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Scene {
    pub(super) at: f64,
    /// Something was shown, and the window does not close.
    pub(super) ready: bool,
    /// It has the keyboard and is in sight.
    pub(super) front: bool,
    pub(super) sheet: bool,
    pub(super) toast: bool,
}

#[derive(Debug, PartialEq)]
pub(super) enum Act {
    Close,
    /// Taken, with nothing to do yet.
    Wait,
    Toast(String),
    HideToast,
    Web(String),
    /// Each language by its tag, after the one of the system. The first is
    /// the one in use.
    Language {
        selected: usize,
        tags: Vec<String>,
    },
    Share {
        text: String,
        /// With exactly as many files.
        files: Option<(PathBuf, u32)>,
    },
    /// The only file of a folder, to be shown by a program of the Mac.
    Show {
        folder: PathBuf,
        mime: String,
        choosing: bool,
    },
    Install(PathBuf),
    /// Any of these types.
    Open(Vec<String>),
    Save {
        mime: String,
        name: String,
    },
    Permission {
        kept: Kept,
        app: String,
        question: String,
        /// Whether Aether gives the app what the permission is for.
        works: bool,
        /// A click led to it. If the user allows, it holds again.
        clicked: bool,
    },
    Account {
        app: String,
        labels: Vec<String>,
    },
    Settings {
        package: String,
        reason: String,
        /// The app asks by itself, so the user is asked first.
        asks: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    WhileOpen,
    InSettings,
    ForAccount,
}

#[derive(Default)]
pub(super) struct Desk {
    clicked: Option<f64>,
    sharing: String,
    files: u32,
    declined: Option<f64>,
    /// The user is in Aether Settings.
    away: bool,
}

impl Desk {
    pub(super) fn click(&mut self, at: f64) {
        self.clicked = Some(at);
    }

    fn take_click(&mut self, at: f64, within: f64) -> bool {
        self.clicked
            .take()
            .is_some_and(|clicked| at - clicked <= within)
    }

    pub(super) fn opened_settings(&mut self) {
        self.declined = None;
        self.away = true;
    }

    pub(super) fn declined_settings(&mut self, at: f64) {
        self.declined = Some(at);
    }

    /// Whether the user comes back from the settings, which the Core awaits.
    pub(super) fn back(&mut self) -> bool {
        std::mem::take(&mut self.away)
    }

    pub(super) fn ask(&mut self, kind: u8, text: &str, scene: Scene) -> Option<Act> {
        let lines = || text.split('\n').map(str::to_owned);
        let at = scene.at;
        match kind {
            4 if text.is_empty() => return scene.toast.then_some(Act::HideToast),
            // The last Activity finished on its own.
            6 if text.is_empty() => return Some(Act::Close),
            // The app asks for these when it wants to, as on Android, and the
            // sheet waits for the user even behind another program.
            11 | 12 | 17 if !scene.ready || scene.sheet => return None,
            11 => {
                let mut fields = text.split('\n');
                let kept = fields.next()?;
                let app = fields.next()?;
                let question = fields.next()?;
                let works = fields.next()?;
                if fields.next().is_some() {
                    return None;
                }
                return Some(Act::Permission {
                    kept: match kept {
                        "0" => Kept::WhileOpen,
                        "1" => Kept::InSettings,
                        "2" => Kept::ForAccount,
                        _ => return None,
                    },
                    app: app.into(),
                    question: question.into(),
                    works: works == "1",
                    clicked: self.take_click(at, CLICK),
                });
            }
            12 => return self.settings(text, scene),
            17 => {
                let mut lines = lines();
                let app = lines.next()?;
                let labels: Vec<_> = lines.collect();
                if labels.is_empty() {
                    return None;
                }
                self.clicked = None;
                return Some(Act::Account { app, labels });
            }
            _ if text.is_empty() || !scene.ready || !scene.front => return None,
            _ => {}
        }
        if !keeps_files(kind) {
            self.sharing.clear();
            self.files = 0;
        }
        match kind {
            1 => (self.take_click(at, CLICK) && web(text)).then(|| Act::Web(text.into())),
            2 | 3 => (!scene.toast).then(|| Act::Toast(text.into())),
            5 => {
                if !self.take_click(at, CLICK) || scene.sheet || scene.toast {
                    return None;
                }
                let mut lines = lines();
                let selected = lines.next()?.parse().ok()?;
                let tags: Vec<_> = lines.collect();
                (!tags.is_empty() && selected <= tags.len())
                    .then_some(Act::Language { selected, tags })
            }
            7 | 10 => {
                let goes_on = self.files > 0 || !self.sharing.is_empty();
                if !(goes_on || self.take_click(at, CLICK)) || scene.sheet {
                    return None;
                }
                self.sharing.push_str(text);
                if kind == 10 {
                    return Some(Act::Wait);
                }
                self.files = 0;
                Some(Act::Share {
                    text: std::mem::take(&mut self.sharing),
                    files: None,
                })
            }
            8 | 9 => {
                if !self.take_click(at, CLICK) || scene.sheet || scene.toast {
                    return None;
                }
                if kind == 8 {
                    return Some(Act::Open(lines().collect()));
                }
                let mut lines = lines();
                Some(Act::Save {
                    mime: lines.next()?,
                    name: lines.next().unwrap_or_default(),
                })
            }
            13 => {
                let files = text.parse().ok().filter(|files| *files > 0)?;
                if !self.take_click(at, CLICK) || scene.sheet {
                    return None;
                }
                self.files = files;
                Some(Act::Wait)
            }
            14 => {
                let files = self.claimed(scene)?;
                Some(Act::Share {
                    text: std::mem::take(&mut self.sharing),
                    files: Some((text.into(), files)),
                })
            }
            15 => {
                // The path may contain newlines. Parse it before consuming the claim.
                let mut fields = text.splitn(3, '\n');
                let choosing = fields.next()?;
                let mime = fields.next()?;
                let folder = fields.next()?;
                (self.claimed(scene)? == 1).then(|| Act::Show {
                    folder: folder.into(),
                    mime: mime.into(),
                    choosing: choosing == "1",
                })
            }
            16 => (self.claimed(scene)? == 1).then(|| Act::Install(text.into())),
            _ => None,
        }
    }

    /// The files that a click promised, once.
    fn claimed(&mut self, scene: Scene) -> Option<u32> {
        if scene.sheet || self.files == 0 {
            return None;
        }
        Some(std::mem::take(&mut self.files))
    }

    fn settings(&mut self, text: &str, scene: Scene) -> Option<Act> {
        let (package, reason) = text.split_once('\n').unwrap_or((text, ""));
        let named = |byte: u8| byte.is_ascii_alphanumeric() || b"._".contains(&byte);
        if self.away || package.is_empty() || !package.bytes().all(named) {
            return None;
        }
        let asks = !(scene.front && self.take_click(scene.at, CLICK_FOR_SETTINGS));
        let refused = |at| scene.at - at < DECLINED;
        if asks && self.declined.is_some_and(refused) {
            return None;
        }
        Some(Act::Settings {
            package: package.into(),
            reason: reason.into(),
            asks,
        })
    }
}

/// The requests that use what a click promised in 13. Any other drops it.
pub(super) fn keeps_files(kind: u8) -> bool {
    matches!(kind, 7 | 10 | 14..=16)
}

/// Only a page on the web with a public name, without a user or a port. An
/// international name is refused too, as the Swift window does.
pub(super) fn web(text: &str) -> bool {
    let plain = |byte: u8| (33..=126).contains(&byte) && byte != b'\\';
    if text.len() > LONGEST || !text.bytes().all(plain) {
        return false;
    }
    let Some((scheme, rest)) = text.split_once("://") else {
        return false;
    };
    if !["http", "https"]
        .iter()
        .any(|s| scheme.eq_ignore_ascii_case(s))
    {
        return false;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.len() > 253 {
        return false;
    }
    let Some((_, last)) = host.rsplit_once('.') else {
        return false;
    };
    let inside = ["local", "localhost", "internal"];
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    host.split('.').all(|label| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label
                .as_bytes()
                .get(..4)
                .is_some_and(|start| start.eq_ignore_ascii_case(b"xn--"))
            && !label.ends_with('-')
            && label.bytes().all(word)
    }) && last.len() >= 2
        && last.bytes().all(|byte| byte.is_ascii_alphabetic())
        && !inside.iter().any(|name| last.eq_ignore_ascii_case(name))
}

/// The place in a list, for a language and for an account.
pub(super) fn place(chosen: Option<u16>) -> [u8; 2] {
    chosen.unwrap_or(u16::MAX).to_be_bytes()
}

pub(super) fn document(path: Option<&Path>) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    match path.map(|path| path.as_os_str().as_bytes()) {
        Some(path) if path.len() <= LONGEST_PATH => [&[1], path].concat(),
        _ => vec![0],
    }
}

/// `None` when the sheet went away without an answer.
pub(super) fn permission(allowed: Option<bool>) -> u8 {
    match allowed {
        Some(true) => 1,
        Some(false) => 2,
        None => 0,
    }
}

/// What the launcher wrote on the standard input of the window.
#[derive(Debug, PartialEq)]
pub(super) enum Dock {
    Show,
    /// The launcher left, or wrote what nobody knows.
    Close,
}

pub(super) fn dock(bytes: &[u8]) -> Dock {
    if !bytes.is_empty() && bytes.iter().all(|byte| *byte == 1) {
        Dock::Show
    } else {
        Dock::Close
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRONT: Scene = Scene {
        at: 100.0,
        ready: true,
        front: true,
        sheet: false,
        toast: false,
    };
    /// Each request that a click leads to, as the Core writes it.
    const CLICKED: [(u8, &str); 6] = [
        (1, "https://example.org"),
        (5, "0\npt-BR"),
        (7, "text"),
        (8, "image/*"),
        (9, "text/plain\nname"),
        (13, "1"),
    ];

    fn clicked() -> Desk {
        let mut desk = Desk::default();
        desk.click(99.5);
        desk
    }

    #[test]
    fn a_click_leads_to_one_request_for_a_second() {
        for (kind, text) in CLICKED {
            assert_eq!(Desk::default().ask(kind, text, FRONT), None, "{kind}");
            let mut desk = clicked();
            assert!(desk.ask(kind, text, FRONT).is_some(), "{kind}");
            if kind != 13 {
                assert_eq!(desk.ask(kind, text, FRONT), None, "{kind} twice");
            }
            let late = Scene { at: 100.6, ..FRONT };
            assert_eq!(clicked().ask(kind, text, late), None, "{kind} late");
        }
    }

    #[test]
    fn nothing_opens_behind_a_program_a_sheet_or_a_window_that_closes() {
        let scenes = [
            Scene {
                ready: false,
                ..FRONT
            },
            Scene {
                front: false,
                ..FRONT
            },
            Scene {
                sheet: true,
                ..FRONT
            },
        ];
        for scene in scenes {
            for (kind, text) in CLICKED {
                let allowed = kind == 1 && scene.sheet;
                let act = clicked().ask(kind, text, scene);
                assert_eq!(act.is_some(), allowed, "{kind} {scene:?}");
            }
            for (kind, text) in [(11, "1\nApp\nuse\n1"), (12, "org.app"), (17, "App\none")] {
                let act = Desk::default().ask(kind, text, scene);
                assert_eq!(act.is_some(), !scene.front, "{kind} {scene:?}");
            }
        }
        let toast = Scene {
            toast: true,
            ..FRONT
        };
        for (kind, text) in [
            (5, "0\npt"),
            (8, "image/*"),
            (9, "a/b"),
            (2, "hi"),
            (3, "hi"),
        ] {
            assert_eq!(clicked().ask(kind, text, toast), None, "{kind}");
        }
        let mut desk = Desk::default();
        assert_eq!(desk.ask(4, "", toast), Some(Act::HideToast));
        assert_eq!(desk.ask(4, "", FRONT), None);
        assert_eq!(desk.ask(3, "hi", FRONT), Some(Act::Toast("hi".into())));
        // An app that finished closes its window wherever it is.
        let hidden = Scene {
            ready: false,
            front: false,
            ..FRONT
        };
        assert_eq!(desk.ask(6, "", hidden), Some(Act::Close));
        for (kind, text) in [(6, "x"), (4, "x"), (0, "x"), (18, "x"), (2, "")] {
            assert_eq!(clicked().ask(kind, text, FRONT), None, "{kind}");
        }
    }

    #[test]
    fn a_share_is_one_click_and_all_its_pieces() {
        let mut desk = clicked();
        assert_eq!(desk.ask(10, "one ", FRONT), Some(Act::Wait));
        let sheet = Scene {
            sheet: true,
            ..FRONT
        };
        assert_eq!(desk.ask(10, "no ", sheet), None);
        let share = |text: &str, files| {
            Some(Act::Share {
                text: text.into(),
                files,
            })
        };
        assert_eq!(desk.ask(7, "two", FRONT), share("one two", None));
        assert_eq!(desk.ask(7, "three", FRONT), None);

        let mut desk = clicked();
        desk.ask(13, "2", FRONT);
        desk.ask(10, "text", FRONT);
        let files = Some((PathBuf::from("/folder"), 2));
        assert_eq!(desk.ask(14, "/folder", FRONT), share("text", files));
        assert_eq!(desk.ask(14, "/folder", FRONT), None);

        // Another request in between drops what was promised.
        let mut desk = clicked();
        desk.ask(10, "old ", FRONT);
        desk.ask(3, "hi", FRONT);
        assert_eq!(desk.ask(7, "new", FRONT), None);
        desk.click(100.0);
        assert_eq!(desk.ask(7, "new", FRONT), share("new", None));
        for (kind, text) in [(15, "0\na/b\n/folder"), (16, "/folder"), (14, "/folder")] {
            let mut desk = clicked();
            desk.ask(13, "1", FRONT);
            desk.ask(3, "hi", FRONT);
            assert_eq!(desk.ask(kind, text, FRONT), None);
            desk.click(100.0);
            desk.ask(13, "2", FRONT);
            let act = desk.ask(kind, text, FRONT);
            assert_eq!(act.is_some(), kind == 14, "one file alone is shown");
            desk.click(100.0);
            desk.ask(13, "1", FRONT);
            assert!(desk.ask(kind, text, FRONT).is_some());
            assert_eq!(desk.ask(kind, text, FRONT), None);
        }
        let mut desk = clicked();
        desk.ask(13, "1", FRONT);
        let shown = Act::Show {
            folder: "/a\nb".into(),
            mime: "image/png".into(),
            choosing: true,
        };
        assert_eq!(desk.ask(15, "1\nimage/png\n/a\nb", FRONT), Some(shown));
        for bad in ["0", "-1", "x", " 1"] {
            assert_eq!(clicked().ask(13, bad, FRONT), None);
        }
    }

    #[test]
    fn the_settings_ask_first_unless_a_click_led_there() {
        let asked =
            |desk: &mut Desk, at| match desk.ask(12, "org.app\nall_files", Scene { at, ..FRONT }) {
                Some(Act::Settings { asks, reason, .. }) if reason == "all_files" => Some(asks),
                None => None,
                other => panic!("{other:?}"),
            };
        let mut desk = Desk::default();
        desk.click(90.0);
        assert_eq!(asked(&mut desk, 100.0), Some(false));
        assert_eq!(asked(&mut desk, 100.0), Some(true), "the click is gone");
        desk.click(90.0);
        let behind = Scene {
            front: false,
            ..FRONT
        };
        let act = desk.ask(12, "org.app", behind);
        assert!(matches!(act, Some(Act::Settings { asks: true, .. })));
        desk.declined_settings(100.0);
        assert_eq!(asked(&mut desk, 159.9), None);
        desk.click(159.0);
        assert_eq!(asked(&mut desk, 159.9), Some(false), "the user asks");
        assert_eq!(asked(&mut desk, 160.0), Some(true));
        desk.opened_settings();
        assert_eq!(asked(&mut desk, 160.0), None, "already there");
        assert!(desk.back() && !desk.back());
        assert_eq!(asked(&mut desk, 159.9), Some(true), "the no is over");
        for bad in ["", "\nall_files", "a/../b", "a?b", "a b"] {
            assert_eq!(Desk::default().ask(12, bad, FRONT), None, "{bad:?}");
        }
    }

    #[test]
    fn questions_and_answers_have_one_shape() {
        let ask = |kind, text: &str| clicked().ask(kind, text, FRONT);
        for (code, kept) in [
            ("0", Some(Kept::WhileOpen)),
            ("1", Some(Kept::InSettings)),
            ("2", Some(Kept::ForAccount)),
            ("3", None),
        ] {
            let expected = kept.map(|kept| Act::Permission {
                kept,
                app: "App".into(),
                question: "use it".into(),
                works: false,
                clicked: true,
            });
            assert_eq!(ask(11, &format!("{code}\nApp\nuse it\n0")), expected);
        }
        for (kind, bad) in [
            (11, "1\nApp\nuse it"),
            (11, "1\nApp\nuse it\n1\nmore"),
            (17, "App"),
            (5, "0"),
            (5, "2\npt"),
            (5, "-1\npt"),
            (5, "x\npt"),
            (15, "1\nimage/png"),
        ] {
            assert_eq!(ask(kind, bad), None, "{bad:?}");
        }
        let tags = vec!["pt".to_owned()];
        assert_eq!(ask(5, "1\npt"), Some(Act::Language { selected: 1, tags }));
        // Two accounts may have the same label.
        let labels = vec!["a".to_owned(), "a".to_owned()];
        let app = "App".into();
        assert_eq!(ask(17, "App\na\na"), Some(Act::Account { app, labels }));
        // The click that led to the list opens nothing else.
        let mut desk = clicked();
        desk.ask(17, "App\na", FRONT);
        assert_eq!(desk.ask(1, "https://example.org", FRONT), None);

        assert_eq!((place(Some(258)), place(None)), ([1, 2], [255, 255]));
        assert_eq!([Some(true), Some(false), None].map(permission), [1, 2, 0]);
        assert_eq!(document(Some(Path::new("/a"))), [1, b'/', b'a']);
        assert_eq!(document(None), [0]);
        assert_eq!(document(Some(Path::new(&"a".repeat(1025)))), [0]);
        assert_eq!(dock(&[1, 1]), Dock::Show);
        for other in [&[][..], &[0], &[1, 2]] {
            assert_eq!(dock(other), Dock::Close);
        }
    }
}
