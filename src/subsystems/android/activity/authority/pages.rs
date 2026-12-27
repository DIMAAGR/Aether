//! The WebView of the app: which package it is, and the way to its pages
//! (AET-226). `WebViewUpdateServiceImpl` and the messages of `android::web`.
use super::*;
use crate::android::{
    facades::{WEB_PAGES_NODE, WEB_UPDATE_NODE},
    package::authority::GET_PACKAGE_INFO,
    web::{self, Piece, provider},
};

pub(crate) const UPDATE_DESCRIPTOR: &str = "android.webkit.IWebViewUpdateService";
const NOTIFY_RELRO_CREATION_COMPLETED: u32 = 1;
const WAIT_FOR_AND_GET_PROVIDER: u32 = 2;
const GET_CURRENT_PACKAGE_NAME: u32 = 6;
const GET_CURRENT_PACKAGE: u32 = 7;
const IS_MULTI_PROCESS_ENABLED: u32 = 8;
/// `WebViewFactory.LIBLOAD_SUCCESS`: the library has nothing to share.
const LIBLOAD_SUCCESS: i32 = 0;
const LIBLOAD_FAILED_LISTING_WEBVIEW_PACKAGES: i32 = 4;
/// `GET_META_DATA`, and what `WebViewFactory` checks of the package.
const PROVIDER_FLAGS: i64 = 0x80 | 0x40 | 0x400;

/// `addPackageDependency` of `IActivityManager`.
pub(super) const ADD_PACKAGE_DEPENDENCY: u32 = 97;

pub(crate) fn known(node: u64, code: u32) -> bool {
    match node {
        WEB_UPDATE_NODE => matches!(
            code,
            NOTIFY_RELRO_CREATION_COMPLETED
                | WAIT_FOR_AND_GET_PROVIDER
                | GET_CURRENT_PACKAGE_NAME
                | GET_CURRENT_PACKAGE
                | IS_MULTI_PROCESS_ENABLED
        ),
        _ => matches!(code, web::ATTACH | web::SEND),
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    /// The answer of the two services, if this is such a call.
    pub(super) fn web_call(&mut self, call: &Call<'_>) -> Option<Parcel> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let mut reply = Writer::default();
        let answered = match call.node {
            WEB_UPDATE_NODE => (request.interface(UPDATE_DESCRIPTOR))
                .and_then(|()| self.web_update(call, &mut reply)),
            WEB_PAGES_NODE if call.code == web::ATTACH => {
                (request.interface(web::DESCRIPTOR)).and_then(|()| self.web_attach(&mut request))
            }
            _ => return None,
        };
        if let Err(error) = answered {
            eprintln!("web: code={}: {error}", call.code);
            reply = Writer::default();
            reply
                .i32(EX_ILLEGAL_STATE)
                .string("this session has no web pages")
                .i32(0);
        } else if reply.bytes.is_empty() {
            reply.i32(0);
        }
        Some(Parcel::new(reply.bytes, Vec::new()))
    }

    fn web_update(&mut self, call: &Call<'_>, reply: &mut Writer) -> io::Result<()> {
        reply.i32(0);
        match call.code {
            NOTIFY_RELRO_CREATION_COMPLETED => {}
            IS_MULTI_PROCESS_ENABLED => {
                reply.i32(1);
            }
            GET_CURRENT_PACKAGE_NAME => {
                if self.web_package(call)?.is_some() {
                    reply.string(provider::PACKAGE);
                } else {
                    reply.i32(-1);
                }
            }
            GET_CURRENT_PACKAGE => match self.web_package(call)? {
                Some(info) => reply.bytes.extend_from_slice(&info),
                None => {
                    reply.i32(0);
                }
            },
            // The provider becomes visible to who asks for it, as
            // grantVisibilityToCaller does.
            WAIT_FOR_AND_GET_PROVIDER => {
                reply.i32(1);
                match self.web_package(call)? {
                    Some(info) => {
                        reply.bytes.extend_from_slice(&info);
                        reply.i32(LIBLOAD_SUCCESS);
                    }
                    None => {
                        reply.i32(0).i32(LIBLOAD_FAILED_LISTING_WEBVIEW_PACKAGES);
                    }
                }
            }
            _ => return Err(io::ErrorKind::Unsupported.into()),
        }
        Ok(())
    }

    /// The `PackageInfo` of the provider, as the package manager writes it
    /// after the exception code, with the flag that says it is there.
    fn web_package(&mut self, call: &Call<'_>) -> io::Result<Option<Vec<u8>>> {
        let (Some(packages), Some(others)) = (&mut self.start.packages, &mut self.start.others)
        else {
            return Ok(None);
        };
        let Some(other) = others.web_provider()? else {
            return Ok(None);
        };
        packages.admit(other);
        let mut question = Writer::default();
        question
            .interface(crate::android::package::authority::DESCRIPTOR)
            .string(provider::PACKAGE)
            .i64(PROVIDER_FLAGS)
            .i32(0);
        let answer = packages.answer(&Call {
            node: NODE,
            code: GET_PACKAGE_INFO,
            parcel: &question.bytes,
            objects: &[],
            ..*call
        });
        match answer.bytes.split_first_chunk::<4>() {
            Some((&[0, 0, 0, 0], info)) if info.starts_with(&[1, 0, 0, 0]) => {
                Ok(Some(info.to_vec()))
            }
            _ => Err(io::Error::other(
                "the package manager did not describe the provider",
            )),
        }
    }

    fn web_attach(&mut self, request: &mut Reader<'_>) -> io::Result<()> {
        let app = request.handle()?;
        if !request.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let internet = (self.start).holds("android.permission.INTERNET", self.start.uid);
        let pages = (self.start.pages.as_mut()).ok_or(io::ErrorKind::NotConnected)?;
        self.app.watch(app)?;
        pages.attach(app, internet).inspect_err(|_| {
            let _ = self.app.forget(app, false);
        })
    }

    /// A message of the app to its pages. `false` for any other call.
    pub(super) fn web_message(&mut self, call: &Call<'_>) -> bool {
        if call.node != WEB_PAGES_NODE || call.code != web::SEND {
            return false;
        }
        if !self.session_notification(call) {
            eprintln!("web: rejected message");
            return true;
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let piece = (|| {
            request.interface(web::DESCRIPTOR)?;
            let piece = Piece {
                kind: request.i32()? as u32,
                page: request.i32()? as u32,
                request: request.i32()? as u32,
                more: request.i32()? != 0,
                text: request.string()?,
            };
            if !request.is_empty() {
                return Err(io::Error::from(io::ErrorKind::InvalidData));
            }
            Ok(piece)
        })();
        let sent = match (piece, &self.start.pages) {
            (Ok(piece), Some(pages)) => pages.send(&piece),
            (Ok(_), None) => Err(io::ErrorKind::NotConnected.into()),
            (Err(error), _) => Err(error),
        };
        if let Err(error) = sent {
            // A piece that is lost would join what is not of one message.
            eprintln!("web: message: {error}");
            self.end_pages();
        }
        true
    }

    /// Give the app what its pages said since the last time.
    pub(super) fn attend_pages(&mut self) {
        let Some(pages) = &mut self.start.pages else {
            return;
        };
        let Some(app) = pages.app() else {
            return;
        };
        let received = pages.receive().and_then(|pieces| {
            (pieces.iter()).try_for_each(|piece| self.app.send(app, web::RECEIVE, message(piece)))
        });
        if let Err(error) = received {
            eprintln!("web: pages: {error}");
            self.end_pages();
        }
    }

    /// Nobody waits for a page after this.
    fn end_pages(&mut self) {
        let ended = (self.start.pages.take()).and_then(|mut pages| pages.end());
        if let Some(app) = ended {
            let gone = Piece {
                kind: web::GONE,
                page: 0,
                request: 0,
                more: false,
                text: "{}".into(),
            };
            let _ = self.app.send(app, web::RECEIVE, message(&gone));
            let _ = self.app.forget(app, false);
        }
    }

    pub(super) fn web_app_died(&mut self, handle: u32) {
        if let Some(pages) = &mut self.start.pages
            && pages.app() == Some(handle)
        {
            pages.end();
            self.start.pages = None;
            let _ = self.app.forget(handle, true);
        }
    }

    /// `PackageManager.FEATURE_WEBVIEW`, true only with the provider.
    pub(super) fn has_web_feature(&mut self, call: &Call<'_>) -> bool {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let asked = (request.interface(crate::android::package::authority::DESCRIPTOR)).is_ok()
            && request.string().is_ok_and(|name| name == provider::FEATURE)
            && request.i32().is_ok_and(|version| version <= 0);
        asked
            && (self.start.others.as_mut()).is_some_and(|others| {
                (others.web_provider())
                    .inspect_err(|error| eprintln!("web: provider: {error}"))
                    .is_ok_and(|found| found.is_some())
            })
    }
}

fn message(piece: &Piece) -> Parcel {
    let mut parcel = Writer::default();
    parcel
        .interface(web::DESCRIPTOR)
        .i32(piece.kind as i32)
        .i32(piece.page as i32)
        .i32(piece.request as i32)
        .i32(piece.more.into())
        .string(&piece.text);
    Parcel::new(parcel.bytes, Vec::new())
}
