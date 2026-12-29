//! Resolve live Binder nodes and publish session snapshots and callbacks.
use super::*;

impl PackageInstaller {
    pub(super) fn session_id_for_node(&self, node: u64) -> Option<i32> {
        let offset = node.checked_sub(FIRST_SESSION_NODE)?;
        let id = i32::try_from(offset).ok()?;
        self.sessions.contains_key(&id).then_some(id)
    }

    pub(super) fn notify(&self, app: &impl App, code: u32, payload: impl Fn(&mut Writer)) {
        for &callback in &self.callbacks {
            let mut w = Writer::default();
            w.interface(CALLBACK_DESCRIPTOR);
            payload(&mut w);
            let _ = app.send(callback, code, Parcel::new(w.bytes, Vec::new()));
        }
    }

    pub(super) fn write_session_slice(&self, reply: &mut Writer, installer_package: &str) {
        let matching = self
            .sessions
            .values()
            .filter(|s| s.belongs_to(installer_package));
        reply.inline_list(
            "android.content.pm.PackageInstaller$SessionInfo",
            matching,
            |w, session| session.write_info(w),
        );
    }
}
