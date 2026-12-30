//! Bionic property-service wire profile for the session's Service Manager.

use super::SessionProperty;
use crate::android::{admission::AdmittedApp, visual_fixture::VisualFixture};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    time::Duration,
};

pub(crate) use crate::core::constants::session::SERVICE_MANAGER_READY as NAME;
const SETPROP2: u32 = 0x0002_0001;
const ERROR_PERMISSION_DENIED: u32 = 0x0018;
const ERROR_INVALID_CMD: u32 = 0x001b;
const ERROR_SET_FAILED: u32 = 0x0024;

pub(crate) enum SessionProduct {
    Framework,
    SystemHome,
    Direct,
    Provision,
    Visual(AdmittedApp),
}

pub(crate) struct Readiness {
    property: SessionProperty,
    session: Option<Box<super::SessionAreas>>,
}

impl Readiness {
    /// The supervisor owns private fixed-size backings and exports only read-only views.
    pub(crate) unsafe fn new(context: File, serial: File) -> io::Result<Self> {
        // SAFETY: the supervisor guarantees the SessionProperty backing invariants.
        let mut property = unsafe { SessionProperty::open_existing(context, serial, NAME)? };
        property.update("false")?;
        Ok(Self {
            property,
            session: None,
        })
    }

    pub(crate) fn with_session(
        mut self,
        mut session: super::SessionAreas,
        private_userdata: Option<std::path::PathBuf>,
        product: SessionProduct,
        no_metrics: bool,
    ) -> io::Result<Self> {
        match product {
            SessionProduct::Framework => {}
            SessionProduct::SystemHome => session.system_user_home(&self.property.publisher)?,
            SessionProduct::Provision => {
                session.direct_product(&self.property.publisher)?;
                session.without_camera_provider(&self.property.publisher)?;
            }
            SessionProduct::Direct | SessionProduct::Visual(_) => {
                session.direct_product(&self.property.publisher)?;
                if let SessionProduct::Visual(app) = product {
                    session.without_camera_provider(&self.property.publisher)?;
                    if omit_text_classifier(app) {
                        session.without_text_classifier(&self.property.publisher)?;
                    }
                }
            }
        }
        if no_metrics {
            session.disable_media_metrics(&self.property.publisher)?;
        }
        if let Some(directory) = private_userdata {
            session.load_persistent(&self.property.publisher, directory)?;
        }
        self.session = Some(Box::new(session));
        Ok(self)
    }

    pub(crate) fn artd_control_context(&self) -> Option<&str> {
        self.session.as_ref()?.artd_control_context()
    }

    pub(crate) fn set(
        &mut self,
        name: &[u8],
        value: &[u8],
        durable: bool,
        authorize: impl FnOnce(&str) -> io::Result<bool>,
    ) -> u32 {
        self.session.as_mut().map_or(ERROR_SET_FAILED, |session| {
            session.set(&self.property.publisher, name, value, durable, authorize)
        })
    }

    /// See `SessionAreas::request_power`. The caller has identified the SystemServer.
    pub(crate) fn request_power(
        &mut self,
        value: &[u8],
        authorize: impl FnOnce(&str) -> io::Result<bool>,
    ) -> u32 {
        self.session.as_mut().map_or(ERROR_SET_FAILED, |session| {
            session.request_power(&self.property.publisher, value, authorize)
        })
    }

    pub(crate) fn update(&mut self, ready: bool) -> io::Result<()> {
        self.property
            .update(if ready { "true" } else { "false" })
            .map(|_| ())
    }
}

fn number(socket: &mut UnixStream) -> io::Result<u32> {
    let mut word = [0; 4];
    socket.read_exact(&mut word)?;
    Ok(u32::from_le_bytes(word))
}

// Consume the entire admitted field even for a mismatch. A truncated
// request must still fail the read instead of receiving a denial status.
fn matches_text<const LIMIT: usize>(socket: &mut UnixStream, expected: &[u8]) -> io::Result<bool> {
    let length = number(socket)? as usize;
    let mut bytes = [0; LIMIT];
    let field = bytes.get_mut(..length).ok_or(io::ErrorKind::InvalidInput)?;
    socket.read_exact(field)?;
    Ok(field == expected)
}

pub(crate) fn serve_readiness(
    mut socket: UnixStream,
    publish: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let timeout = Some(Duration::from_secs(12));
    socket.set_read_timeout(timeout)?;
    socket.set_write_timeout(timeout)?;
    let command = match number(&mut socket) {
        Ok(command) => command,
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
        Err(error) => return Err(error),
    };
    let status = if command != SETPROP2 {
        ERROR_INVALID_CMD
    } else if !matches_text::<128>(&mut socket, NAME.as_bytes())?
        || !matches_text::<91>(&mut socket, b"true")?
    {
        ERROR_PERMISSION_DENIED
    } else {
        match publish() {
            Ok(()) => 0,
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                ERROR_PERMISSION_DENIED
            }
            Err(_) => ERROR_SET_FAILED,
        }
    };
    socket.write_all(&status.to_le_bytes())
}

// Only reviewed, non-selectable labels and a button. Never infer demand
// from the UID, an empty Binder trace or the absence of an IME. Any other
// admitted app keeps the TextClassifier, as on Android.
pub(crate) fn omit_text_classifier(app: AdmittedApp) -> bool {
    matches!(
        app.fixture(),
        Some(
            VisualFixture::Hello
                | VisualFixture::Counter
                | VisualFixture::Isolation
                | VisualFixture::Media
        )
    )
}

#[test]
fn classifier_is_preserved_for_editing_layout_and_third_parties() {
    use VisualFixture::*;
    assert!(omit_text_classifier(Hello.app()));
    assert!(omit_text_classifier(Counter.app()));
    assert!(omit_text_classifier(Isolation.app()));
    assert!(omit_text_classifier(Media.app()));
    assert!(!omit_text_classifier(Input.app()));
    assert!(!omit_text_classifier(Layout.app()));
    assert!(
        AdmittedApp::all()
            .filter(|app| app.fixture().is_none())
            .all(|app| !omit_text_classifier(app))
    );
}
