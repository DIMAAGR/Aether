//! Foreground text toasts on the session display. Only Binder identities
//! and the timeout live past the synchronous presentation receipt.
use super::*;
use std::time::{Duration, Instant};

pub(super) const DESCRIPTOR: &str = "android.app.INotificationManager";
pub(super) const ENQUEUE: u32 = 3;
pub(super) const CANCEL: u32 = 5;
const CALLBACK: &str = "android.app.ITransientNotificationCallback";
const SHOWN: u32 = 1;
const HIDDEN: u32 = 2;

pub(crate) enum ToastAction<'a> {
    Show(&'a str, bool),
    Hide,
    /// Show a notification, or change the one with this number. The flag
    /// asks for a banner and its sound.
    Notify(u64, &'a notification::Notice, bool),
    Withdraw(u64),
}

pub(super) struct Visible {
    token: Option<u32>,
    callback: Option<u32>,
    deadline: Instant,
}

impl Visible {
    fn notify(&self, app: &impl App, code: u32) {
        if let Some(handle) = self.callback {
            let mut request = Writer::default();
            request.interface(CALLBACK);
            if let Err(error) = app.send(handle, code, Parcel::new(request.bytes, vec![])) {
                note(format_args!(
                    "notification: toast callback {code} failed: {error}"
                ));
            }
        }
    }

    pub(super) fn release(self, app: &impl App) -> io::Result<()> {
        let token = self.token.map(|h| app.forget(h, false)).transpose();
        let callback = self.callback.map(|h| app.forget(h, false)).transpose();
        token?;
        callback?;
        Ok(())
    }

    pub(super) fn died(&mut self, app: &impl App, cookie: u64) {
        for slot in [&mut self.token, &mut self.callback] {
            if let Some(handle) = slot.take_if(|h| u64::from(*h) == cookie) {
                if let Err(error) = app.forget(handle, true) {
                    note(format_args!("notification: dead toast handle: {error}"));
                }
                self.deadline = Instant::now();
            }
        }
    }
}

impl<A: App> Facades<'_, A> {
    pub(crate) fn toast_deadline(
        &mut self,
        now: Instant,
        hide: impl FnOnce() -> io::Result<bool>,
    ) -> io::Result<Option<Instant>> {
        if let Some(toast) = &self.toast {
            if toast.deadline > now {
                return Ok(Some(toast.deadline));
            }
            self.hide_toast(hide)?;
        }
        Ok(None)
    }

    fn hide_toast(&mut self, hide: impl FnOnce() -> io::Result<bool>) -> io::Result<()> {
        if let Some(toast) = self.toast.take() {
            let result = hide();
            if matches!(result, Ok(true)) {
                toast.notify(self.app, HIDDEN);
            }
            toast.release(self.app)?;
            result?;
        }
        Ok(())
    }

    pub(super) fn text_toast(
        &mut self,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        present: impl FnOnce(ToastAction<'_>) -> io::Result<bool>,
    ) -> Result<(), Refusal> {
        let invalid = || malformed(io::ErrorKind::InvalidData.into());
        if !crate::android::binder::FixturePrincipal::matches_visual_context(call.security_context)
            || request.string().map_err(malformed)? != package
        {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "toast outside session".into(),
            ));
        }
        let token_offset = request.position();
        let token = request.handle().map_err(malformed)?;
        if token == 0 {
            return Err(invalid());
        }
        if call.code == CANCEL {
            finish(request)?;
            if call.objects != [token_offset] {
                return Err(invalid());
            }
            if self.toast.as_ref().is_some_and(|t| t.token == Some(token)) {
                self.hide_toast(|| present(ToastAction::Hide))
                    .map_err(|_| unanswered("toast removal failed"))?;
            }
            return Ok(());
        }
        if request.i32().map_err(malformed)? != 1 {
            return Err(invalid());
        }
        // TextUtils.writeToParcel. Spanned strings with no spans are plain.
        let kind = request.i32().map_err(malformed)?;
        let text = request.string8().map_err(malformed)?.ok_or_else(invalid)?;
        if kind != 1 && (kind != 0 || request.i32().map_err(malformed)? != 0) {
            return Err(unanswered("unsupported toast spans"));
        }
        let duration = request.i32().map_err(malformed)?;
        let ui = request.i32().map_err(malformed)?;
        let display = request.i32().map_err(malformed)?;
        let offset = request.position();
        let callback = request.nullable_handle().map_err(malformed)?;
        finish(request)?;
        if !matches!(duration, 0 | 1)
            || !matches!(ui, 0 | 1)
            || match callback {
                Some(h) => h == 0 || h == token || call.objects != [token_offset, offset],
                None => call.objects != [token_offset],
            }
        {
            return Err(invalid());
        }
        if display != 0 || text.is_empty() || self.toast.is_some() {
            reply.i32(0);
            return Ok(());
        }
        self.app
            .watch(token)
            .map_err(|_| unanswered("toast token unavailable"))?;
        if let Some(h) = callback
            && self.app.watch(h).is_err()
        {
            self.app
                .forget(token, false)
                .map_err(|_| unanswered("toast release failed"))?;
            return Err(unanswered("toast callback unavailable"));
        }
        let shown = present(ToastAction::Show(&text, duration == 1));
        let delay = Duration::from_millis(if duration == 1 { 3500 } else { 2000 });
        let toast = Visible {
            token: Some(token),
            callback,
            deadline: Instant::now() + delay,
        };
        if matches!(shown, Ok(true)) {
            toast.notify(self.app, SHOWN);
            self.toast = Some(toast);
            reply.i32(1);
        } else {
            if let Err(error) = shown {
                note(format_args!(
                    "notification: toast presentation failed: {error}"
                ));
            }
            toast
                .release(self.app)
                .map_err(|_| unanswered("toast release failed"))?;
            reply.i32(0);
        }
        Ok(())
    }
}
