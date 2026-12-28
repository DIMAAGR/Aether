//! Closed product topology shared by the launcher and its child. The adapter
//! agrees to these role names before it receives any service endpoint.
use super::{AdmittedApp, Principal};
use std::{borrow::Cow, io};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Install,
    Prepare,
    Preview,
    Window,
}

impl Mode {
    pub(super) fn tag(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Prepare => "prepare",
            Self::Preview => "preview",
            Self::Window => "window",
        }
    }

    pub(super) fn visual(self) -> bool {
        matches!(self, Self::Preview | Self::Window)
    }
}

pub(super) const PROPERTIES: [(&str, Principal); 4] = [
    ("system_server", Principal::SystemServer),
    ("lmkd", Principal::Lmkd),
    ("lmkd", Principal::Lmkd),
    ("servicemanager", Principal::ServiceManager),
];

pub(super) type Role = (Cow<'static, str>, Principal);

pub(super) fn roles(app: Option<AdmittedApp>) -> Vec<Role> {
    use Principal::*;
    let mut roles = Vec::with_capacity(if app.is_some() { 15 } else { 13 });
    roles.extend(
        [
            ("servicemanager", ServiceManager),
            ("system_server", SystemServer),
            ("apexd", Apexd),
            ("hal_health_default", Health),
            // The second channel is a reserve for a replacement, never an
            // additional service to start alongside the first one.
            ("lmkd", Lmkd),
            ("lmkd", Lmkd),
            ("audioserver", AudioServer),
            ("gatekeeperd", Gatekeeper),
            ("keystore", Keystore),
        ]
        .map(|(label, role)| (Cow::Borrowed(label), role)),
    );
    if let Some(app) = app {
        roles.push(("hal_graphics_allocator_default".into(), GraphicsAllocator));
        roles.push((format!("visual-{}", app.stem()).into(), VisualProbe(app)));
    }
    roles.extend(
        [
            ("shell", Shell),
            ("netd", Netd),
            ("vold", Vold),
            ("installd", Installd),
        ]
        .map(|(label, role)| (Cow::Borrowed(label), role)),
    );
    roles
}

pub(super) struct Layout<'a> {
    pub mode: Mode,
    pub areas: &'a str,
    pub roles: Vec<Role>,
    pub fds: Vec<i32>,
    pub trace: bool,
}

impl<'a> Layout<'a> {
    pub(super) fn parse(args: &'a [String]) -> io::Result<Self> {
        use io::ErrorKind::InvalidInput;
        let [tag, stem, areas, channels @ .., output] = args else {
            return Err(InvalidInput.into());
        };
        let mode = [Mode::Install, Mode::Prepare, Mode::Preview, Mode::Window]
            .into_iter()
            .find(|mode| mode.tag() == tag)
            .ok_or(InvalidInput)?;
        let app = if mode.visual() {
            Some(
                AdmittedApp::all()
                    .find(|app| app.stem() == stem)
                    .ok_or(InvalidInput)?,
            )
        } else if stem == "-" {
            None
        } else {
            return Err(InvalidInput.into());
        };
        let roles = roles(app);
        // Policy + artd + readiness triple + manager pipe ends. A preview
        // adds a socket, a window also supplies input. Activity uses a pair.
        let count = 7
            + PROPERTIES.len()
            + roles.len()
            + usize::from(mode.visual())
            + usize::from(mode == Mode::Window)
            + 2 * usize::from(mode != Mode::Install);
        if areas.is_empty() || channels.len() != count {
            return Err(InvalidInput.into());
        }
        let trace = output != "-";
        let mut fds = Vec::with_capacity(count + usize::from(trace));
        for value in channels.iter().chain(trace.then_some(output)) {
            let fd = value.parse::<i32>().map_err(|_| InvalidInput)?;
            if fd < 3 || fds.contains(&fd) {
                return Err(InvalidInput.into());
            }
            fds.push(fd);
        }
        Ok(Self {
            mode,
            areas,
            roles,
            fds,
            trace,
        })
    }
}
