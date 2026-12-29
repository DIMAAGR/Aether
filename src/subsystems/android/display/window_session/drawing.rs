//! Consume the draw acknowledgement before revealing a ready window.
use super::*;

impl<'a, A: App> WindowSessions<'a, A> {
    /// The pid whose window drew its first frame.
    pub(super) fn finish_drawing(
        &mut self,
        session: u64,
        request: &mut Reader<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Option<u32>, Refusal> {
        let client = client(request)?;
        post_draw_transaction(request).map_err(malformed)?;
        let _seq = request.i32().map_err(malformed)?;
        finish(request)?;
        let index = self
            .windows
            .iter()
            .position(|w| (w.session, w.client) == (session, client))
            .ok_or_else(|| refused(EX_ILLEGAL_ARGUMENT, "unknown window"))?;
        let window = &self.windows[index];
        if window.background.is_some() && (window.dialog.is_some() || !window.shown) {
            // It draws again when its Activity comes back.
            return Ok(None);
        }
        if window.returning && window.layout.is_none() {
            // The last frame of a window hidden meanwhile.
            return Ok(None);
        }
        if self.awaits_parent(window) {
            if window.layout.is_none() {
                return Err(refused(EX_ILLEGAL_STATE, "drawn before its surface"));
            }
            self.windows[index].waiting = true;
            return Ok(None);
        }
        if let Some(dialog) = window.dialog
            && !window.shown
            && !window.is_overlay()
            && !self
                .windows
                .iter()
                .any(|w| w.app.surface == dialog.base && w.background.is_some())
            && !self.ready(dialog.base, compositor)
        {
            if window.layout.is_none() {
                return Err(refused(EX_ILLEGAL_STATE, "drawn before its surface"));
            }
            self.windows[index].waiting = true;
            return Ok(None);
        }
        self.reveal(index, compositor)
    }
}
