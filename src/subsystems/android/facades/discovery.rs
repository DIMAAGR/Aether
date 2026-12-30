//! `NsdManager`, the services of the local network. The session browses and
//! announces nothing, so every request fails at once through the callback, as
//! r1 reports an mDNS backend that does not start.
use super::*;

pub(super) const DESCRIPTOR: &str = "android.net.nsd.INsdManager";
// The module renames its hidden classes when it is built.
pub(super) const CONNECTOR: &str = "android.net.connectivity.android.net.nsd.INsdServiceConnector";
const CALLBACK: &str = "android.net.connectivity.android.net.nsd.INsdManagerCallback";
const CONNECT: u32 = 1;
const START_DAEMON: u32 = 6;
const UNREGISTER_SERVICE_INFO_CALLBACK: u32 = 9;
const FAILURE_INTERNAL_ERROR: i32 = 0;
const MAX_CLIENTS: usize = 64;

/// The failure that `INsdManagerCallback` has for a request of the connector.
fn failure(code: u32) -> Option<u32> {
    Some(match code {
        1 => 7,  // registerService
        2 => 9,  // unregisterService
        3 => 2,  // discoverServices
        4 => 5,  // stopDiscovery
        5 => 11, // resolveService
        7 => 13, // stopResolution
        8 => 15, // registerServiceInfoCallback
        _ => return None,
    })
}

pub(super) fn known(node: u64, code: u32) -> bool {
    match node {
        DISCOVERY_NODE => code == CONNECT,
        _ => {
            owns(node)
                && (failure(code).is_some()
                    || matches!(code, START_DAEMON | UNREGISTER_SERVICE_INFO_CALLBACK))
        }
    }
}

/// The connector of each client is a node of its own.
pub(super) fn owns(node: u64) -> bool {
    (FIRST_CONNECTOR_NODE..FIRST_CONNECTOR_NODE + MAX_CLIENTS as u64).contains(&node)
}

#[derive(Default)]
pub(super) struct Discovery {
    pub(super) allowed: bool,
    /// The callback of each connector.
    clients: Vec<Option<u32>>,
}

impl Discovery {
    pub(super) fn connect(
        &mut self,
        app: &impl App,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        let callback = request.nullable_handle().map_err(malformed)?;
        request.i32().map_err(malformed)?; // the backend, of which there is none
        finish(request)?;
        if !self.allowed {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "NsdService: Neither user nor current process has android.permission.INTERNET."
                    .into(),
            ));
        }
        let callback = callback
            .filter(|handle| *handle != 0)
            .ok_or_else(|| Refusal::Exception(EX_NULL_POINTER, "no callback".into()))?;
        let free = self.clients.iter().position(Option::is_none);
        let at = free.unwrap_or(self.clients.len());
        if at == MAX_CLIENTS {
            return Err(unanswered("too many discovery clients"));
        }
        app.watch(callback).map_err(|error| {
            note(format_args!("discovery: callback not kept: {error}"));
            unanswered("discovery callback not watched")
        })?;
        if at == self.clients.len() {
            self.clients.push(None);
        }
        self.clients[at] = Some(callback);
        push_binder(reply, offsets, FIRST_CONNECTOR_NODE + at as u64);
        Ok(())
    }

    /// The rest of a request only says what to look for.
    pub(super) fn answer(
        &self,
        app: &impl App,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let Some(code) = failure(call.code) else {
            return Ok(());
        };
        let key = request.i32().map_err(malformed)?;
        let at = (call.node - FIRST_CONNECTOR_NODE) as usize;
        let callback = (self.clients.get(at).copied().flatten())
            .ok_or_else(|| unanswered("discovery client is gone"))?;
        let mut w = Writer::default();
        w.interface(CALLBACK).i32(key).i32(FAILURE_INTERNAL_ERROR);
        if let Err(error) = app.send(callback, code, Parcel::new(w.bytes, Vec::new())) {
            note(format_args!("discovery: failure not told: {error}"));
        }
        Ok(())
    }

    pub(super) fn died(&mut self, app: &impl App, cookie: u64) -> bool {
        let gone = |client: &&mut Option<u32>| client.is_some_and(|h| u64::from(h) == cookie);
        let Some(handle) = self.clients.iter_mut().find(gone).and_then(Option::take) else {
            return false;
        };
        if let Err(error) = app.forget(handle, true) {
            note(format_args!(
                "discovery: release dead callback failed: {error}"
            ));
        }
        true
    }

    pub(super) fn release(&mut self, app: &impl App) -> io::Result<()> {
        let mut result = Ok(());
        for handle in self.clients.drain(..).flatten() {
            result = result.and(app.forget(handle, false));
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::Recorder, *};

    #[test]
    fn a_request_to_the_local_network_fails_through_its_callback() {
        let app = Recorder::default();
        let mut discovery = Discovery::default();
        let connect = |discovery: &mut Discovery, handle: u32| {
            let (mut w, mut objects) = (Writer::default(), Vec::new());
            w.handle(&mut objects, handle);
            w.i32(1);
            let (mut reply, mut offsets) = (Writer::default(), Vec::new());
            let mut request = Reader::with_objects(&w.bytes, &objects);
            discovery
                .connect(&app, &mut request, &mut reply, &mut offsets)
                .map(|()| offsets.len())
        };
        let refused = connect(&mut discovery, 30);
        assert!(matches!(refused, Err(Refusal::Exception(EX_SECURITY, _))));
        discovery.allowed = true;
        assert!(matches!(connect(&mut discovery, 30), Ok(1)));
        assert!(matches!(connect(&mut discovery, 31), Ok(1)));
        for (code, told) in [(1, 7), (3, 2), (4, 5), (5, 11), (7, 13), (8, 15)] {
            let call = Call {
                node: FIRST_CONNECTOR_NODE + 1,
                code,
                uid: 10009,
                pid: 7,
                security_context: b"",
                parcel: &[],
                objects: &[],
            };
            assert!(known(call.node, code));
            let mut w = Writer::default();
            w.i32(9).i32(1);
            discovery
                .answer(&app, &call, &mut Reader::new(&w.bytes))
                .ok()
                .unwrap();
            let (handle, sent, parcel) = app.sent.borrow_mut().pop().unwrap();
            assert_eq!((handle, sent), (31, told));
            let mut r = Reader::new(&parcel.bytes);
            r.interface(CALLBACK).unwrap();
            assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (9, 0));
        }
        assert!(!known(FIRST_CONNECTOR_NODE, 10));
        assert!(discovery.died(&app, 30));
        assert!(!discovery.died(&app, 30));
        discovery.release(&app).unwrap();
        assert_eq!(*app.forgotten.borrow(), [(30, true), (31, false)]);
    }
}
